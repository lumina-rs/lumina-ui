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
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use web_time::Instant;

use lumina::backend::{RenderError, SurfaceFailure};
use lumina::{
    Color, DecideInputs, Effect, Engine, FramePacer, Key, Modifiers, Pace, Renderer, Shortcut,
    ShortcutRegistry, Signal, View, ViewTree,
};
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::Window;

#[cfg(feature = "overlays")]
use crate::overlay::StandardResolver;
use crate::theme::ThemeContext;

#[cfg(all(
    feature = "devtools",
    not(any(target_os = "android", target_os = "ios"))
))]
mod devtools_highlight;
#[cfg(all(
    feature = "devtools",
    not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
))]
type DevToolsHandle = lumina_devtools::DevToolsServer;
#[cfg(all(feature = "devtools", target_arch = "wasm32"))]
type DevToolsHandle = lumina_devtools::WasmDevToolsClient;
#[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
mod headless;
#[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
pub use headless::{ScriptAction, SnapConfig, SnapError};
#[cfg(target_os = "macos")]
mod macos_menu;
#[cfg(feature = "overlays")]
pub(crate) mod menu_bar;
#[cfg(feature = "overlays")]
pub use menu_bar::MenuBarStyle;
mod windows;
pub use windows::{ClosePolicy, WindowId, WindowManager, WindowSpec};

/// Android activity handle passed to [`AppBuilder::run_android`] from
/// `android_main`. Re-exported from `winit` so application crates do not need
/// to match `android-activity` versions separately.
#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

/// Why an [`AppBuilder::run`] ended before the window closed normally.
///
/// The happy path (window opened, ran, closed) returns `Ok(())`. These are
/// the ways startup or the event loop can fail instead — each fatal, with no
/// state left to recover to.
#[derive(Debug)]
#[non_exhaustive]
pub enum AppRunError {
    /// The winit event loop could not be created, or ran into an OS error.
    EventLoop(winit::error::EventLoopError),
    /// The renderer could not be initialized (window or GPU surface).
    Renderer(RenderError),
    /// Headless GPU rendering or PNG output failed.
    #[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
    Headless(lumina::HeadlessError),
    /// Headless snapshot configuration or layout failed.
    #[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
    Snap(SnapError),
    /// [`run`](AppBuilder::run) was called without a preceding
    /// [`build`](AppBuilder::build) — there is no view to render.
    NotBuilt,
}

impl std::fmt::Display for AppRunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EventLoop(e) => write!(f, "event loop error: {e}"),
            Self::Renderer(e) => write!(f, "renderer initialization failed: {e}"),
            #[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
            Self::Headless(e) => write!(f, "headless rendering failed: {e}"),
            #[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
            Self::Snap(e) => write!(f, "headless snapshot failed: {e}"),
            Self::NotBuilt => write!(f, "run() called before build()"),
        }
    }
}

impl std::error::Error for AppRunError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::EventLoop(e) => Some(e),
            Self::Renderer(e) => Some(e),
            #[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
            Self::Headless(e) => Some(e),
            #[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
            Self::Snap(e) => Some(e),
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

#[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
impl From<lumina::HeadlessError> for AppRunError {
    fn from(e: lumina::HeadlessError) -> Self {
        Self::Headless(e)
    }
}

#[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
impl From<SnapError> for AppRunError {
    fn from(e: SnapError) -> Self {
        Self::Snap(e)
    }
}

#[cfg(not(target_arch = "wasm32"))]
type SignalOp<T> = Box<dyn FnOnce(&Signal<T>) + Send>;

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    /// UI-thread signal drain closures bound by [`MainThreadSender::bind`].
    /// Each slot lives until the last cloned [`SignalSender`] drops its lease
    /// (which posts a final drain + removal on the FIFO main-thread channel).
    static SIGNAL_SLOTS: RefCell<std::collections::HashMap<u64, Box<dyn FnMut()>>> =
        RefCell::new(std::collections::HashMap::new());
}

#[cfg(not(target_arch = "wasm32"))]
fn next_signal_slot_id() -> u64 {
    static NEXT_SLOT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT_SLOT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

#[cfg(not(target_arch = "wasm32"))]
fn drain_signal_slot(slot_id: u64) {
    // Take the drain closure out of the thread-local map before running it so
    // any signal write inside cannot re-enter `SIGNAL_SLOTS` while borrowed.
    let Some(mut drainer) = SIGNAL_SLOTS
        .try_with(|slots| slots.borrow_mut().remove(&slot_id))
        .ok()
        .flatten()
    else {
        return;
    };
    drainer();
    let _ = SIGNAL_SLOTS.try_with(|slots| {
        slots.borrow_mut().entry(slot_id).or_insert(drainer);
    });
}

#[cfg(all(test, not(target_arch = "wasm32")))]
fn signal_slot_count() -> usize {
    SIGNAL_SLOTS.with(|slots| slots.borrow().len())
}

#[cfg(not(target_arch = "wasm32"))]
fn remove_signal_slot(slot_id: u64) {
    // Perform one final drain before discarding so writes enqueued right
    // before the last `SignalSender` dropped are never lost.
    if let Some(mut f) = SIGNAL_SLOTS
        .try_with(|slots| slots.borrow_mut().remove(&slot_id))
        .ok()
        .flatten()
    {
        f();
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct SlotLease {
    slot_id: u64,
    sender: MainThreadSender,
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for SlotLease {
    fn drop(&mut self) {
        let slot_id = self.slot_id;
        self.sender.send(move || remove_signal_slot(slot_id));
    }
}

/// A cloneable, `Send` handle bound to a UI-thread [`Signal<T>`].
///
/// Created on the UI thread via [`MainThreadSender::bind`]. Because
/// [`Signal<T>`] is single-threaded (`Rc`), move a `SignalSender<T>` into
/// `std::thread::spawn` or a worker task to update the signal without
/// `thread_local!` boilerplate.
///
/// Updates are delivered on the main thread during the next frame's
/// `RedrawRequested` handling, waking an idle window automatically.
#[cfg(not(target_arch = "wasm32"))]
pub struct SignalSender<T> {
    lease: Arc<SlotLease>,
    pending: Arc<std::sync::Mutex<Vec<SignalOp<T>>>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl<T> Clone for SignalSender<T> {
    fn clone(&self) -> Self {
        Self {
            lease: Arc::clone(&self.lease),
            pending: Arc::clone(&self.pending),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<T> std::fmt::Debug for SignalSender<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignalSender")
            .field("slot_id", &self.lease.slot_id)
            .finish()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<T: Clone + Send + 'static> SignalSender<T> {
    fn enqueue(&self, op: SignalOp<T>) {
        if let Ok(mut guard) = self.pending.lock() {
            guard.push(op);
        }
        let slot_id = self.lease.slot_id;
        self.lease.sender.send(move || drain_signal_slot(slot_id));
    }

    /// Schedules `signal.set(value)` on the UI thread (notifies only if
    /// `value` differs per `PartialEq`).
    pub fn set(&self, value: T)
    where
        T: PartialEq,
    {
        self.enqueue(Box::new(move |sig| sig.set(value)));
    }

    /// Schedules `signal.set_unchecked(value)` on the UI thread (works for
    /// types that do not implement `PartialEq`).
    pub fn set_unchecked(&self, value: T) {
        self.enqueue(Box::new(move |sig| sig.set_unchecked(value)));
    }

    /// Schedules `signal.update(f)` on the UI thread.
    pub fn update(&self, f: impl FnOnce(&mut T) + Send + 'static)
    where
        T: PartialEq,
    {
        self.enqueue(Box::new(move |sig| sig.update(f)));
    }

    /// Schedules `signal.update_unchecked(f)` on the UI thread without cloning
    /// `T` or requiring `PartialEq`.
    pub fn update_unchecked(&self, f: impl FnOnce(&mut T) + Send + 'static) {
        self.enqueue(Box::new(move |sig| sig.update_unchecked(f)));
    }

    /// Schedules `signal.mutate(f)` on the UI thread, notifying observers only
    /// when `f` returns `true`.
    pub fn mutate(&self, f: impl FnOnce(&mut T) -> bool + Send + 'static) {
        self.enqueue(Box::new(move |sig| {
            sig.mutate(f);
        }));
    }
}

/// A cloneable, `Send` handle for posting closures to the main thread.
///
/// Background threads can use this to safely update signals after completing
/// work. Use [`bind`](Self::bind) to obtain a `Send` [`SignalSender<T>`] bound
/// to a specific UI-thread [`Signal<T>`], or [`send`](Self::send) to post an
/// arbitrary `Send` closure. For reactive async fetches driven by signals,
/// prefer [`lumina::Resource`].
///
/// Obtained via [`AppContext::main_thread_sender()`].
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
pub struct MainThreadSender {
    tx: std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>,
    proxy: Option<winit::event_loop::EventLoopProxy<()>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl MainThreadSender {
    #[cfg(any(feature = "headless", feature = "test-harness"))]
    pub(crate) fn headless(tx: std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>) -> Self {
        Self { tx, proxy: None }
    }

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
        if let Some(proxy) = &self.proxy {
            let _ = proxy.send_event(());
        }
    }

    /// Binds a UI-thread [`Signal<T>`] to a cloneable, `Send`
    /// [`SignalSender<T>`] that worker threads can write to directly.
    ///
    /// Must be called on the UI thread (for example inside `build` or an event
    /// handler). When all clones of the returned `SignalSender<T>` are dropped,
    /// the UI-thread slot is cleaned up automatically after draining any final
    /// queued updates.
    pub fn bind<T: Clone + Send + 'static>(&self, signal: &Signal<T>) -> SignalSender<T> {
        let slot_id = next_signal_slot_id();
        let pending: Arc<std::sync::Mutex<Vec<SignalOp<T>>>> =
            Arc::new(std::sync::Mutex::new(Vec::new()));
        let pending_for_drain = Arc::clone(&pending);
        let signal = signal.clone();

        SIGNAL_SLOTS.with(|slots| {
            slots.borrow_mut().insert(
                slot_id,
                Box::new(move || {
                    let ops: Vec<SignalOp<T>> = match pending_for_drain.lock() {
                        Ok(mut guard) => std::mem::take(&mut *guard),
                        Err(_) => Vec::new(),
                    };
                    for op in ops {
                        op(&signal);
                    }
                }),
            );
        });

        SignalSender {
            lease: Arc::new(SlotLease {
                slot_id,
                sender: self.clone(),
            }),
            pending,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    /// Set by [`request_close`], taken by the runner once per turn of its loop.
    static CLOSE_REQUESTED: Cell<bool> = const { Cell::new(false) };
}

/// Default leading inset (in logical points) assumed for native macOS
/// traffic-light buttons when `full_size_content` is active without an
/// explicit `traffic_light_inset`.
#[cfg(any(target_os = "macos", test))]
const DEFAULT_MACOS_TRAFFIC_LIGHT_INSET_X: f32 = 14.0;

/// Width of the 3-button macOS traffic-light cluster (`12 × 3 + 8 × 2 = 52 pt`)
/// plus `12 pt` trailing breathing room before the first toolbar control.
#[cfg(any(target_os = "macos", test))]
const MACOS_TRAFFIC_LIGHT_CLUSTER_CLEARANCE: f32 = 64.0;

/// Pure macOS formula computing leading titlebar clearance in logical points
/// from a window's `MacosWindowChrome`, decoration state, and fullscreen state.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn compute_macos_titlebar_clearance(
    chrome: Option<&lumina::MacosWindowChrome>,
    decorated: bool,
    fullscreen: bool,
) -> f32 {
    if !decorated || fullscreen {
        return 0.0;
    }
    let Some(titlebar) = chrome.and_then(|c| c.titlebar.as_ref()) else {
        return 0.0;
    };
    if !titlebar.full_size_content {
        return 0.0;
    }
    let inset_x = titlebar
        .traffic_light_inset
        .and_then(|[x, _]| x.is_finite().then_some(x.max(0.0) as f32))
        .unwrap_or(DEFAULT_MACOS_TRAFFIC_LIGHT_INSET_X);
    inset_x + MACOS_TRAFFIC_LIGHT_CLUSTER_CLEARANCE
}

/// Computes active leading titlebar clearance for the current target platform.
/// Always returns `0.0` on non-macOS targets.
pub(crate) fn compute_titlebar_clearance(
    chrome: Option<&lumina::MacosWindowChrome>,
    decorated: bool,
    fullscreen: bool,
) -> f32 {
    #[cfg(target_os = "macos")]
    {
        compute_macos_titlebar_clearance(chrome, decorated, fullscreen)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (chrome, decorated, fullscreen);
        0.0
    }
}

fn session_titlebar_clearance(session: &WindowSession) -> f32 {
    #[cfg(not(target_arch = "wasm32"))]
    let (decorated, fullscreen) = session
        .window
        .as_ref()
        .map_or((session.decorations, false), |w| {
            (w.is_decorated(), w.fullscreen().is_some())
        });
    #[cfg(target_arch = "wasm32")]
    let (decorated, fullscreen) = (false, false);
    compute_titlebar_clearance(session.macos_chrome.as_ref(), decorated, fullscreen)
}

/// Applies macOS pre-creation titlebar/shadow attributes to `winit`'s
/// `WindowAttributes` so frame 0 opens with the requested unified titlebar and
/// avoids an initial non-full-size flash.
#[cfg(target_os = "macos")]
pub(crate) fn apply_macos_chrome_window_attributes(
    mut attrs: winit::window::WindowAttributes,
    chrome: Option<&lumina::MacosWindowChrome>,
) -> winit::window::WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS;

    let Some(chrome) = chrome else {
        return attrs;
    };
    if let Some(titlebar) = &chrome.titlebar {
        attrs = attrs
            .with_fullsize_content_view(titlebar.full_size_content)
            .with_titlebar_transparent(titlebar.transparent_titlebar)
            .with_title_hidden(titlebar.hide_title)
            .with_movable_by_window_background(titlebar.movable_by_background);
    }
    if let Some(utility) = &chrome.utility {
        attrs = attrs.with_has_shadow(utility.has_shadow);
    }
    attrs
}

/// Starts an interactive OS window drag on the active window.
///
/// Call this from a left-button `on_pointer_down` handler on a custom titlebar
/// or floating HUD header when running without OS window decorations
/// ([`AppBuilder::decorations`]`(false)`). Executes synchronously inside the
/// pointer-down event so platforms like macOS AppKit capture the current
/// mouse-down event. No-op when no window is active or on platforms that do
/// not support app-initiated window moves.
///
/// # Example
///
/// ```ignore
/// View::new()
///     .style(Style::new().cursor(CursorStyle::Grab))
///     .on_pointer_down(|e| {
///         if e.button == 0 {
///             lumina_ui::drag_window();
///             EventResult::Consume
///         } else {
///             EventResult::Propagate
///         }
///     })
/// ```
#[cfg(not(target_arch = "wasm32"))]
pub fn drag_window() {
    crate::window_scope::with_ambient(|ambient| {
        if let Some(window) = ambient
            .active_window
            .borrow()
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
        {
            let _ = window.drag_window();
        }
    });
}

/// Toggles native OS window decorations (titlebar and frame) on the active
/// window at runtime.
///
/// Useful for floating HUDs or focus modes that switch between a borderless
/// chrome-free shell and a standard decorated window without recreating the
/// surface. No-op when no window is active.
#[cfg(not(target_arch = "wasm32"))]
pub fn set_window_decorations(decorations: bool) {
    crate::window_scope::with_ambient(|ambient| {
        if let Some(window) = ambient
            .active_window
            .borrow()
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
        {
            window.set_decorations(decorations);
        }
    });
}

/// Asks the app to close its window, as the window's close button does.
///
/// The [`on_close`](AppBuilder::on_close) handler is asked first and can
/// cancel it; with no handler the window closes. Call it from anything the
/// runner runs on the main thread: a shortcut, a menu item's action, a
/// button's `on_click`. The runner acts on it before it next waits for
/// input, after the calling handler has returned.
///
/// This is how a Quit command closes the app. Ending the process instead
/// skips `on_close`, and with it any unsaved-changes prompt.
///
/// # Example
///
/// ```ignore
/// app("Editor")
///     .shortcut(Shortcut::quit(), "Quit", lumina_ui::request_close)
///     .on_close(move || !doc.is_dirty() || confirm_discard())
/// ```
#[cfg(not(target_arch = "wasm32"))]
pub fn request_close() {
    CLOSE_REQUESTED.set(true);
}

/// Whether [`request_close`] was called since the last take.
#[cfg(not(target_arch = "wasm32"))]
fn take_close_request() -> bool {
    CLOSE_REQUESTED.replace(false)
}

/// Whether the window may close: the `on_close` handler's answer, or yes
/// when the app registered none.
#[cfg(not(target_arch = "wasm32"))]
fn close_allowed(close_fn: &mut Option<Box<dyn FnMut() -> bool>>) -> bool {
    close_fn.as_mut().is_none_or(|f| f())
}

/// Whether the browser should prompt before unloading the page.
///
/// Returned by [`AppBuilder::on_before_unload`]. Using an explicit enum avoids
/// polarity confusion with [`AppBuilder::on_close`], where `true` *allows*
/// closing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnloadDecision {
    /// Let the tab close or navigate away without prompting.
    Allow,
    /// Ask the browser to show its native "Leave site?" confirmation dialog.
    Prompt,
}

#[cfg(target_arch = "wasm32")]
struct BeforeUnloadGuard {
    window: web_sys::Window,
    closure: wasm_bindgen::closure::Closure<dyn FnMut(web_sys::BeforeUnloadEvent)>,
}

#[cfg(target_arch = "wasm32")]
impl Drop for BeforeUnloadGuard {
    fn drop(&mut self) {
        use wasm_bindgen::JsCast;
        let _ = self.window.remove_event_listener_with_callback(
            "beforeunload",
            self.closure.as_ref().unchecked_ref(),
        );
    }
}

#[cfg(target_arch = "wasm32")]
fn install_before_unload_listener(
    mut f: Box<dyn FnMut() -> UnloadDecision>,
) -> Option<BeforeUnloadGuard> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    let window = web_sys::window()?;
    let closure = Closure::<dyn FnMut(web_sys::BeforeUnloadEvent)>::new(
        move |event: web_sys::BeforeUnloadEvent| {
            if f() == UnloadDecision::Prompt {
                // Both calls are required across browsers: `preventDefault`
                // per the HTML spec and `returnValue = ""` for Chromium/Safari.
                event.prevent_default();
                event.set_return_value("");
            }
        },
    );
    if window
        .add_event_listener_with_callback("beforeunload", closure.as_ref().unchecked_ref())
        .is_err()
    {
        return None;
    }
    Some(BeforeUnloadGuard { window, closure })
}

#[cfg(target_arch = "wasm32")]
struct BrowserBackGuard {
    window: web_sys::Window,
    closure: wasm_bindgen::closure::Closure<dyn FnMut(web_sys::PopStateEvent)>,
}

#[cfg(target_arch = "wasm32")]
impl Drop for BrowserBackGuard {
    fn drop(&mut self) {
        use wasm_bindgen::JsCast;
        let _ = self
            .window
            .remove_event_listener_with_callback("popstate", self.closure.as_ref().unchecked_ref());
    }
}

#[cfg(target_arch = "wasm32")]
struct WebBrowserBack {
    machine: Rc<RefCell<crate::back::BrowserBackMachine>>,
    pending_pops: Rc<Cell<u32>>,
    _guard: Option<BrowserBackGuard>,
}

#[cfg(target_arch = "wasm32")]
fn current_history_state_is_sentinel() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Ok(history) = window.history() else {
        return false;
    };
    history
        .state()
        .ok()
        .and_then(|value| value.as_string())
        .as_deref()
        == Some(crate::back::BROWSER_BACK_SENTINEL)
}

#[cfg(target_arch = "wasm32")]
fn apply_browser_back_action(action: crate::back::BrowserBackAction) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(history) = window.history() else {
        return;
    };
    match action {
        crate::back::BrowserBackAction::None => {}
        crate::back::BrowserBackAction::PushSentinel => {
            let state = wasm_bindgen::JsValue::from_str(crate::back::BROWSER_BACK_SENTINEL);
            if let Err(err) = history.push_state_with_url(&state, "", None) {
                tracing::debug!("failed to push browser back sentinel: {err:?}");
            }
        }
        crate::back::BrowserBackAction::NavigateBack => {
            if let Err(err) = history.back() {
                tracing::debug!("failed to forward browser history.back(): {err:?}");
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn install_browser_back(active_window: Rc<RefCell<Option<Arc<Window>>>>) -> Option<WebBrowserBack> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    let window = web_sys::window()?;
    let mut initial_machine = crate::back::BrowserBackMachine::new(true);
    initial_machine.adopt_initial_history_state(current_history_state_is_sentinel());
    let machine = Rc::new(RefCell::new(initial_machine));
    let pending_pops = Rc::new(Cell::new(0u32));

    let listener_machine = Rc::clone(&machine);
    let listener_pops = Rc::clone(&pending_pops);
    let closure =
        Closure::<dyn FnMut(web_sys::PopStateEvent)>::new(move |event: web_sys::PopStateEvent| {
            let state_is_sentinel =
                event.state().as_string().as_deref() == Some(crate::back::BROWSER_BACK_SENTINEL);
            if listener_machine.borrow_mut().on_popstate(state_is_sentinel)
                == crate::back::PopStateDirective::DispatchBack
            {
                listener_pops.set(listener_pops.get().saturating_add(1));
                if let Some(win) = active_window.borrow().as_ref() {
                    win.request_redraw();
                }
            }
        });
    if window
        .add_event_listener_with_callback("popstate", closure.as_ref().unchecked_ref())
        .is_err()
    {
        return None;
    }
    Some(WebBrowserBack {
        machine,
        pending_pops,
        _guard: Some(BrowserBackGuard { window, closure }),
    })
}

/// An OS-level file drag-and-drop event.
///
/// Winit sends one event per file, so multi-file drops produce
/// multiple `Dropped` events in sequence.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
#[non_exhaustive]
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
pub(crate) enum BackgroundSource {
    /// A fixed color.
    Static(Color),
    /// A reactive color that updates when the signal changes.
    Reactive(Signal<Color>),
}

/// Stable identifier for a remappable application command (e.g. `"file.save"`).
///
/// Decouples command identity from its physical [`Shortcut`] so users can remap
/// bindings at runtime without moving handlers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ActionId(pub &'static str);

impl ActionId {
    /// Returns the underlying dotted identifier string.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl std::fmt::Display for ActionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl From<&'static str> for ActionId {
    fn from(value: &'static str) -> Self {
        Self(value)
    }
}

/// Configuration for registering a named, remappable action via [`AppBuilder::action`].
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ActionSpec {
    /// Stable dotted command identifier (e.g. `"file.save"`).
    pub id: ActionId,
    /// Human-readable command name shown in shortcut directories.
    pub display_name: String,
    /// Category heading used to group commands (e.g. `"File"`, `"Edit"`).
    pub category: String,
    /// Default key combination, or `None` if unbound by default.
    pub default_shortcut: Option<Shortcut>,
    /// Optional secondary shortcut active only while the binding stays on its
    /// default (e.g. `Delete` alongside `Backspace`).
    pub alternate_shortcut: Option<Shortcut>,
    /// Whether this action fires even when a text widget has IME focus.
    pub global: bool,
}

impl ActionSpec {
    /// Starts building an action specification with the given stable ID and display name.
    pub fn new(id: impl Into<ActionId>, display_name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            display_name: display_name.into(),
            category: "General".to_string(),
            default_shortcut: None,
            alternate_shortcut: None,
            global: false,
        }
    }

    /// Sets the display category (e.g. `"File"`, `"Edit"`, `"View"`).
    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.category = category.into();
        self
    }

    /// Sets the factory default shortcut for this action.
    pub fn default_shortcut(mut self, shortcut: Shortcut) -> Self {
        self.default_shortcut = Some(shortcut.normalized());
        self
    }

    /// Sets an alternate shortcut that remains active while this action uses its default binding.
    pub fn alternate_shortcut(mut self, shortcut: Shortcut) -> Self {
        self.alternate_shortcut = Some(shortcut.normalized());
        self
    }

    /// Marks whether this action fires even while a text input has focus.
    pub fn global(mut self, global: bool) -> Self {
        self.global = global;
        self
    }
}

/// Live metadata and active key binding for one registered command.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ActionBinding {
    /// Stable dotted identifier for this command.
    pub id: ActionId,
    /// Human-readable command name.
    pub display_name: String,
    /// Category heading used to group commands.
    pub category: String,
    /// Factory default shortcut.
    pub default_shortcut: Option<Shortcut>,
    /// Active shortcut, or `None` when explicitly unbound (e.g. displaced by a swap).
    pub current_shortcut: Option<Shortcut>,
    /// Alternate shortcut honored while the binding matches `default_shortcut`.
    pub alternate_shortcut: Option<Shortcut>,
    /// Whether this action fires even when a text widget has IME focus.
    pub global: bool,
}

impl ActionBinding {
    /// Returns `true` when `current_shortcut` differs from `default_shortcut`.
    pub fn is_customized(&self) -> bool {
        let cur = self.current_shortcut.as_ref().map(Shortcut::normalized);
        let def = self.default_shortcut.as_ref().map(Shortcut::normalized);
        cur != def
    }

    /// Returns `true` if a physical keypress matches this action's active binding.
    pub fn matches(&self, key: Key, ctrl: bool, shift: bool, alt: bool, cmd: bool) -> bool {
        if let Some(ref sc) = self.current_shortcut
            && sc.matches(key, ctrl, shift, alt, cmd)
        {
            return true;
        }
        if !self.is_customized()
            && let Some(ref alt_sc) = self.alternate_shortcut
            && alt_sc.matches(key, ctrl, shift, alt, cmd)
        {
            return true;
        }
        false
    }
}

#[derive(Default)]
struct ActionRegistryInner {
    bindings: Vec<ActionBinding>,
    pending_overrides: std::collections::BTreeMap<String, Option<Shortcut>>,
}

/// Shared, reactive table of remappable [`ActionBinding`]s.
///
/// Cloning is cheap (reference-counted). Pass a shared registry to
/// [`AppBuilder::with_actions`] before registering `.action(...)` handlers so
/// live updates from a keybindings editor immediately take effect in the
/// runner's dispatch loop and notify reactive menus/tooltips via [`revision`](Self::revision).
#[derive(Clone)]
pub struct ActionRegistry {
    inner: Rc<RefCell<ActionRegistryInner>>,
    revision: Signal<u64>,
}

impl Default for ActionRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionRegistry {
    /// Creates an empty action registry.
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(ActionRegistryInner::default())),
            revision: Signal::new(0),
        }
    }

    /// Reactive revision counter bumped whenever bindings change.
    pub fn revision(&self) -> Signal<u64> {
        self.revision.clone()
    }

    fn bump(&self) {
        self.revision.update(|r| *r = r.wrapping_add(1));
    }

    /// Registers an [`ActionSpec`] in declaration order, automatically applying
    /// any pending override matching `spec.id`.
    pub fn register(&self, spec: ActionSpec) {
        let mut inner = self.inner.borrow_mut();
        let default_shortcut = spec.default_shortcut.map(|s| s.normalized());
        let alternate_shortcut = spec.alternate_shortcut.map(|s| s.normalized());
        let current_shortcut = match inner.pending_overrides.get(spec.id.0) {
            Some(overridden) => overridden.as_ref().map(Shortcut::normalized),
            None => default_shortcut.clone(),
        };
        let binding = ActionBinding {
            id: spec.id,
            display_name: spec.display_name,
            category: spec.category,
            default_shortcut,
            current_shortcut,
            alternate_shortcut,
            global: spec.global,
        };
        if let Some(existing) = inner.bindings.iter_mut().find(|b| b.id == spec.id) {
            *existing = binding;
        } else {
            inner.bindings.push(binding);
        }
        drop(inner);
        self.bump();
    }

    /// Returns a snapshot of all registered bindings in registration order.
    pub fn bindings(&self) -> Vec<ActionBinding> {
        self.inner.borrow().bindings.clone()
    }

    /// Returns the binding for `id`, if registered.
    pub fn binding(&self, id: ActionId) -> Option<ActionBinding> {
        self.inner
            .borrow()
            .bindings
            .iter()
            .find(|b| b.id == id)
            .cloned()
    }

    /// Returns the currently active shortcut for `id` (or `None` if unbound/unknown).
    pub fn shortcut(&self, id: ActionId) -> Option<Shortcut> {
        self.inner
            .borrow()
            .bindings
            .iter()
            .find(|b| b.id == id)
            .and_then(|b| b.current_shortcut.clone())
    }

    /// Returns the platform-formatted shortcut label for `id` (e.g., `"⌘D"` on
    /// macOS or `"Ctrl+D"` on Windows/Linux), or `None` if unbound/unknown.
    pub fn shortcut_display(&self, id: ActionId) -> Option<String> {
        self.shortcut(id).map(|s| s.display())
    }

    /// Formats `label` with `id`'s active shortcut in parentheses (`"{label}
    /// ({shortcut})"`), or returns `label` alone when `id` is unbound.
    pub fn tooltip_with_shortcut(&self, label: &str, id: ActionId) -> String {
        match self.shortcut_display(id) {
            Some(sc) => format!("{label} ({sc})"),
            None => label.to_string(),
        }
    }

    /// Updates the active shortcut for `id` (`None` unbinds it). Returns `true`
    /// if `id` was registered and changed.
    pub fn set_shortcut(&self, id: ActionId, shortcut: Option<Shortcut>) -> bool {
        let normalized = shortcut.map(|s| s.normalized());
        let mut inner = self.inner.borrow_mut();
        let Some(binding) = inner.bindings.iter_mut().find(|b| b.id == id) else {
            return false;
        };
        if binding.current_shortcut == normalized {
            return false;
        }
        binding.current_shortcut = normalized.clone();
        if binding.is_customized() {
            inner.pending_overrides.insert(id.0.to_string(), normalized);
        } else {
            inner.pending_overrides.remove(id.0);
        }
        drop(inner);
        self.bump();
        true
    }

    /// Resets `id` back to its factory default shortcut.
    pub fn reset(&self, id: ActionId) -> bool {
        let mut inner = self.inner.borrow_mut();
        let Some(idx) = inner.bindings.iter().position(|b| b.id == id) else {
            return false;
        };
        inner.pending_overrides.remove(id.0);
        if !inner.bindings[idx].is_customized() {
            return false;
        }
        let default = inner.bindings[idx].default_shortcut.clone();
        inner.bindings[idx].current_shortcut = default;
        drop(inner);
        self.bump();
        true
    }

    /// Resets every registered action back to its factory default shortcut.
    pub fn reset_all(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.pending_overrides.clear();
        for binding in &mut inner.bindings {
            binding.current_shortcut = binding.default_shortcut.clone();
        }
        drop(inner);
        self.bump();
    }

    /// Returns only the bindings that currently differ from their defaults,
    /// suitable for persisting to `keybindings.json`.
    pub fn overrides(&self) -> std::collections::BTreeMap<String, Option<Shortcut>> {
        self.inner
            .borrow()
            .bindings
            .iter()
            .filter(|b| b.is_customized())
            .map(|b| (b.id.0.to_string(), b.current_shortcut.clone()))
            .collect()
    }

    /// Returns `true` if at least one action differs from its factory default.
    pub fn has_overrides(&self) -> bool {
        self.inner
            .borrow()
            .bindings
            .iter()
            .any(ActionBinding::is_customized)
    }

    /// Overlays persisted user overrides onto the registry.
    ///
    /// Overrides for actions not yet registered are remembered and applied when
    /// those actions register. When a user override collides with another
    /// action's uncustomized default binding, the user's binding wins and the
    /// displaced default is unbound; each `(overridden_id, displaced_id)` pair
    /// is returned so callers can log startup warnings.
    pub fn apply_overrides(
        &self,
        overrides: &std::collections::BTreeMap<String, Option<Shortcut>>,
    ) -> Vec<(ActionId, ActionId)> {
        let mut collisions = Vec::new();
        let mut inner = self.inner.borrow_mut();
        for (id_str, sc) in overrides {
            let normalized = sc.as_ref().map(Shortcut::normalized);
            inner
                .pending_overrides
                .insert(id_str.clone(), normalized.clone());
            if let Some(binding) = inner.bindings.iter_mut().find(|b| b.id.0 == id_str) {
                binding.current_shortcut = normalized;
            }
        }
        // Resolve collisions where a newly introduced default matches a user override:
        // prefer the user's binding and unbind the colliding default.
        let customized: Vec<(ActionId, Shortcut)> = inner
            .bindings
            .iter()
            .filter(|b| overrides.contains_key(b.id.0))
            .filter_map(|b| b.current_shortcut.clone().map(|sc| (b.id, sc)))
            .collect();
        for (winner_id, sc) in customized {
            for other in &mut inner.bindings {
                if other.id != winner_id
                    && !overrides.contains_key(other.id.0)
                    && other.current_shortcut.as_ref() == Some(&sc)
                {
                    other.current_shortcut = None;
                    collisions.push((winner_id, other.id));
                }
            }
        }
        drop(inner);
        self.bump();
        collisions
    }

    /// Returns `true` if the physical keypress matches the action identified by `id`.
    pub fn matches_action(
        &self,
        id: ActionId,
        key: Key,
        ctrl: bool,
        shift: bool,
        alt: bool,
        cmd: bool,
    ) -> bool {
        self.inner
            .borrow()
            .bindings
            .iter()
            .find(|b| b.id == id)
            .is_some_and(|b| b.matches(key, ctrl, shift, alt, cmd))
    }
}

/// A registered keyboard shortcut with its handler.
pub(crate) struct ShortcutEntry {
    pub(crate) action_id: Option<ActionId>,
    pub(crate) shortcut: Shortcut,
    pub(crate) name: String,
    handler: Box<dyn FnMut()>,
    global: bool,
}

#[derive(Clone)]
pub(crate) enum AppClock {
    Real(Instant),
    #[cfg(all(
        any(feature = "headless", feature = "test-harness"),
        not(target_arch = "wasm32")
    ))]
    Virtual(Rc<Cell<Duration>>),
}

impl AppClock {
    fn elapsed(&self) -> Duration {
        match self {
            Self::Real(start) => start.elapsed(),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness"),
                not(target_arch = "wasm32")
            ))]
            Self::Virtual(elapsed) => elapsed.get(),
        }
    }
}

/// Built-in action ID for toggling the Trace Scope overlay (or dumping the
/// flight-recorder ring buffer when built with `trace-capture` only).
///
/// Customize its binding via [`AppBuilder::trace_hotkey`] or remap it at
/// runtime via [`ActionRegistry::set_shortcut`].
pub const ACTION_TRACE_SCOPE: ActionId = ActionId("lumina.trace_scope");

/// Pre-render callback producing an optional GPU command buffer submitted
/// before Lumina's frame pass.
#[cfg(all(
    any(feature = "headless", feature = "test-harness-gpu"),
    not(target_arch = "wasm32")
))]
pub(crate) type PreRenderFn =
    Box<dyn FnMut(&wgpu::Device, &wgpu::Queue) -> Option<wgpu::CommandBuffer>>;

enum ForeignTextureOp {
    Update(lumina::ForeignTextureId, Arc<wgpu::TextureView>),
    Unregister(lumina::ForeignTextureId),
}

/// Runtime handle for swapping or releasing registered
/// [`ForeignTextureId`](lumina::ForeignTextureId) views from UI callbacks.
///
/// Obtain a cheap clone via [`AppContext::foreign_textures`] (or
/// [`SetupContext::foreign_textures`]) and call [`update`](Self::update)
/// whenever a [`foreign_viewport`](crate::foreign_viewport) receives
/// [`ViewportEvent::Resize`](crate::ViewportEvent::Resize). Queued updates are
/// flushed right before the frame's pre-render callbacks and compositor pass,
/// so a texture recreated inside `ViewportEvent::Resize` renders at the new
/// size on the very same frame.
#[derive(Clone, Default)]
pub struct ForeignTextureUpdater {
    pending: Rc<RefCell<Vec<ForeignTextureOp>>>,
    wake: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
}

impl ForeignTextureUpdater {
    /// Queues a replacement [`wgpu::TextureView`] for an already-registered
    /// foreign texture `id`.
    ///
    /// Consecutive updates for the same `id` before the next flush coalesce to
    /// the latest view so intermediate resizes never allocate throwaway bind
    /// groups.
    pub fn update(&self, id: lumina::ForeignTextureId, view: Arc<wgpu::TextureView>) {
        let mut queue = self.pending.borrow_mut();
        if let Some(ForeignTextureOp::Update(existing_id, existing_view)) = queue.last_mut()
            && *existing_id == id
        {
            *existing_view = view;
        } else {
            // Coalesce an earlier pending update for `id` unless an unregister
            // for `id` follows it.
            let mut replaced = false;
            for op in queue.iter_mut().rev() {
                match op {
                    ForeignTextureOp::Update(existing_id, existing_view) if *existing_id == id => {
                        *existing_view = view.clone();
                        replaced = true;
                        break;
                    }
                    ForeignTextureOp::Unregister(existing_id) if *existing_id == id => break,
                    _ => {}
                }
            }
            if !replaced {
                queue.push(ForeignTextureOp::Update(id, view));
            }
        }
        drop(queue);
        self.request_wake();
    }

    /// Queues unregistration of `id`, releasing its bind group and texture
    /// view reference before the next frame.
    pub fn unregister(&self, id: lumina::ForeignTextureId) {
        let mut queue = self.pending.borrow_mut();
        queue.retain(
            |op| !matches!(op, ForeignTextureOp::Update(existing_id, _) if *existing_id == id),
        );
        queue.push(ForeignTextureOp::Unregister(id));
        drop(queue);
        self.request_wake();
    }

    fn set_wake(&self, waker: Rc<dyn Fn()>) {
        *self.wake.borrow_mut() = Some(waker);
    }

    fn request_wake(&self) {
        let waker = self.wake.borrow().clone();
        if let Some(wake) = waker {
            wake();
        }
    }

    pub(crate) fn flush_renderer(&self, renderer: &mut Renderer<'static>) {
        let ops: Vec<ForeignTextureOp> = self.pending.borrow_mut().drain(..).collect();
        for op in ops {
            match op {
                ForeignTextureOp::Update(id, view) => {
                    if let Err(err) = renderer.update_foreign_texture(id, view) {
                        tracing::warn!(id = ?id, error = %err, "failed to update foreign texture");
                    }
                }
                ForeignTextureOp::Unregister(id) => {
                    if let Err(err) = renderer.unregister_foreign_texture(id) {
                        tracing::warn!(id = ?id, error = %err, "failed to unregister foreign texture");
                    }
                }
            }
        }
    }

    #[cfg(all(
        any(feature = "headless", feature = "test-harness-gpu"),
        not(target_arch = "wasm32")
    ))]
    pub(crate) fn flush_headless(&self, ctx: &mut lumina::HeadlessContext) {
        let ops: Vec<ForeignTextureOp> = self.pending.borrow_mut().drain(..).collect();
        for op in ops {
            match op {
                ForeignTextureOp::Update(id, view) => {
                    if let Err(err) = ctx.update_foreign_texture(id, view) {
                        tracing::warn!(id = ?id, error = %err, "failed to update headless foreign texture");
                    }
                }
                ForeignTextureOp::Unregister(id) => {
                    tracing::debug!(
                        id = ?id,
                        "headless context releases foreign textures on drop; skipping explicit unregister"
                    );
                }
            }
        }
    }
}

/// Context passed to the build function each frame.
///
/// Cheap to clone (`Rc`/`Arc` handles) so build closures can move a clone into
/// button `on_click` or menu handlers to open, focus, or close windows.
#[derive(Clone)]
pub struct AppContext {
    pub(crate) window_id: WindowId,
    pub(crate) window_manager: WindowManager,
    pub(crate) window: Option<Arc<Window>>,
    pub(crate) clock: AppClock,
    pub(crate) shortcut_registry: Rc<ShortcutRegistry<String>>,
    pub(crate) actions: ActionRegistry,
    pub(crate) foreign_textures: ForeignTextureUpdater,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) main_thread_sender: MainThreadSender,
    #[cfg(feature = "trace-capture")]
    pub(crate) trace_recorder: Option<lumina_devtools::trace::TraceRecorderHandle>,
}

impl AppContext {
    /// Returns the opaque [`WindowId`] of the window currently being built.
    ///
    /// Always [`WindowId::PRIMARY`] for the primary window.
    pub fn window_id(&self) -> WindowId {
        self.window_id
    }

    /// Returns a cloneable [`WindowManager`] handle for opening, focusing,
    /// closing, or querying application windows from event handlers.
    pub fn windows(&self) -> WindowManager {
        self.window_manager.clone()
    }

    /// Queues creation of a new secondary window and wakes the event loop so
    /// it materializes on the next turn.
    ///
    /// Returns the new window's [`WindowId`] immediately. Works from button
    /// `on_click`, menu items, shortcuts, and `on_setup`.
    pub fn open_window(
        &self,
        spec: WindowSpec,
        build: impl FnMut(&AppContext) -> View + 'static,
    ) -> WindowId {
        self.window_manager.open_window(spec, build)
    }

    /// Requests closing the window identified by `id` (routes through its
    /// `on_close` hook and honors [`ClosePolicy`]).
    pub fn close_window(&self, id: WindowId) {
        self.window_manager.close_window(id);
    }

    /// Requests OS focus for the window identified by `id`.
    pub fn focus_window(&self, id: WindowId) {
        self.window_manager.focus_window(id);
    }

    /// Updates the OS title of the window identified by `id`.
    pub fn set_window_title(&self, id: WindowId, title: impl Into<String>) {
        self.window_manager.set_window_title(id, title);
    }

    /// Returns `true` if `id` is currently open.
    ///
    /// Reactive: reading this inside `build`, `component()`, or `menu_bar()`
    /// automatically updates when windows open or close.
    pub fn is_window_open(&self, id: WindowId) -> bool {
        self.window_manager.is_window_open(id)
    }

    /// Returns all currently open window IDs in creation order.
    ///
    /// Reactive: reading this inside `build`, `component()`, or `menu_bar()`
    /// automatically updates when windows open or close.
    pub fn open_window_ids(&self) -> Vec<WindowId> {
        self.window_manager.open_window_ids()
    }

    /// Returns the reactive [`Signal<Vec<WindowId>>`] of currently open windows.
    pub fn open_windows_signal(&self) -> Signal<Vec<WindowId>> {
        self.window_manager.open_windows_signal()
    }

    /// Returns the current title of `id`, if open.
    ///
    /// Reactive: subscribes to title updates as well as window open/close.
    pub fn window_title(&self, id: WindowId) -> Option<String> {
        self.window_manager.window_title(id)
    }

    /// Returns the OS window, or `None` when rendering headlessly without a window.
    pub fn window(&self) -> Option<&Window> {
        self.window.as_deref()
    }

    /// Sets the OS window title when running windowed; a no-op when headless.
    pub fn set_title(&self, title: &str) {
        if let Some(window) = &self.window {
            window.set_title(title);
        }
        self.window_manager
            .record_title(self.window_id, title.to_string());
    }

    /// Updates this window's native macOS chrome (titlebar, traffic-light
    /// inset, behind-window vibrancy, and utility-window styling) at runtime.
    ///
    /// Takes effect on the next turn of the event loop. Cleanly no-ops on
    /// non-macOS targets or when rendering headlessly.
    pub fn set_macos_chrome(&self, chrome: lumina::MacosWindowChrome) {
        self.window_manager.set_macos_chrome(self.window_id, chrome);
    }

    /// Starts a native outbound OS drag-and-drop session carrying `payload`
    /// from this window.
    ///
    /// Call from a pointer-down or drag-initiation handler. Cleanly no-ops on
    /// unsupported targets or when rendering headlessly.
    pub fn begin_outbound_drag(&self, payload: lumina::OutboundDragPayload) {
        self.window_manager
            .begin_outbound_drag(self.window_id, payload);
    }

    /// Returns the effective display preferences (system reading with any app
    /// overrides applied). Reactive when read inside `build`, `component()`,
    /// or `menu_bar()`.
    pub fn preferences(&self) -> lumina::SystemPreferences {
        crate::preferences()
    }

    /// Returns the underlying OS display preferences without app overrides.
    /// Reactive when read inside `build`, `component()`, or `menu_bar()`.
    pub fn system_preferences(&self) -> lumina::SystemPreferences {
        crate::system_preferences()
    }

    /// Returns the active display-preference overrides set by the app.
    pub fn preference_overrides(&self) -> lumina::PreferenceOverrides {
        crate::preference_overrides()
    }

    /// Sets display-preference overrides axis-by-axis. Takes effect on the
    /// next frame when the renderer adopts them.
    pub fn set_preference_overrides(&self, overrides: lumina::PreferenceOverrides) {
        crate::set_preference_overrides(overrides);
    }

    /// Overrides the text scale factor (`Some(scale)` pins the scale; `None`
    /// resumes following the system), leaving all other override axes intact.
    pub fn set_text_scale_override(&self, scale: Option<f32>) {
        let mut overrides = crate::preference_overrides();
        overrides.text_scale = scale;
        crate::set_preference_overrides(overrides);
    }

    /// Overrides the accent colour (`None` follows the system,
    /// `Some(Some(color))` pins `color`, `Some(None)` clears any OS accent
    /// back to the theme's own default), leaving all other override axes intact.
    pub fn set_accent_color_override(&self, accent: Option<Option<lumina::Color>>) {
        let mut overrides = crate::preference_overrides();
        overrides.accent_color = accent;
        crate::set_preference_overrides(overrides);
    }

    /// Elapsed time since the app started, in seconds.
    ///
    /// Uses wall-clock time when running windowed and virtual time during
    /// headless PNG rendering.
    pub fn elapsed(&self) -> f64 {
        self.clock.elapsed().as_secs_f64()
    }

    /// Returns the shortcut registry for use with [`shortcut_overlay()`](crate::shortcut_overlay).
    pub fn shortcuts(&self) -> &ShortcutRegistry<String> {
        &self.shortcut_registry
    }

    /// Returns the live remappable action registry configured on this app.
    pub fn actions(&self) -> &ActionRegistry {
        &self.actions
    }

    /// Dispatches a registered [`ActionId`] handler asynchronously on the UI thread.
    ///
    /// Invokes the handler registered via [`AppBuilder::action`] matching `id`,
    /// regardless of whether a keyboard shortcut is currently bound to it.
    pub fn dispatch_action(&self, id: ActionId) {
        crate::dispatch_action(id);
    }

    /// Returns a cloneable handle for updating or unregistering
    /// [`ForeignTextureId`](lumina::ForeignTextureId) views at runtime (for
    /// example inside a [`foreign_viewport`](crate::foreign_viewport)
    /// [`ViewportEvent::Resize`](crate::ViewportEvent::Resize) callback).
    pub fn foreign_textures(&self) -> ForeignTextureUpdater {
        self.foreign_textures.clone()
    }

    /// Returns a sender for posting closures or signal updates to the main thread.
    ///
    /// Because [`Signal<T>`] is single-threaded (`Rc`), call
    /// [`MainThreadSender::bind`] on the UI thread to get a `Send`
    /// [`SignalSender<T>`] you can move into `std::thread::spawn`. For reactive
    /// async fetches driven by signals, prefer [`lumina::Resource`].
    ///
    /// # Example
    ///
    /// ```no_run
    /// use lumina_ui::prelude::*;
    ///
    /// fn spawn_load(cx: &AppContext, data: &Signal<String>) {
    ///     let tx = cx.main_thread_sender().bind(data);
    ///     std::thread::spawn(move || {
    ///         let result = "loaded from worker".to_string();
    ///         tx.set(result);
    ///     });
    /// }
    /// ```
    #[cfg(not(target_arch = "wasm32"))]
    pub fn main_thread_sender(&self) -> MainThreadSender {
        self.main_thread_sender.clone()
    }

    /// Returns the active flight-recorder handle, if `trace-capture` is enabled.
    ///
    /// Use this inside menu items, buttons, or background callbacks to record
    /// named markers ([`TraceRecorderHandle::mark`](crate::TraceRecorderHandle::mark)),
    /// dump `.lumina-trace` bug-report bundles, or toggle arming at runtime.
    #[cfg(feature = "trace-capture")]
    pub fn trace_recorder(&self) -> Option<&lumina_devtools::trace::TraceRecorderHandle> {
        self.trace_recorder.as_ref()
    }

    #[cfg(all(feature = "test-harness", not(target_arch = "wasm32")))]
    pub(crate) fn for_test(
        clock: AppClock,
        shortcut_registry: Rc<ShortcutRegistry<String>>,
        actions: ActionRegistry,
        foreign_textures: ForeignTextureUpdater,
        main_thread_sender: MainThreadSender,
    ) -> Self {
        let window_manager = WindowManager::new();
        window_manager.mark_opened(WindowId::PRIMARY, String::new());
        Self {
            window_id: WindowId::PRIMARY,
            window_manager,
            window: None,
            clock,
            shortcut_registry,
            actions,
            foreign_textures,
            main_thread_sender,
            #[cfg(feature = "trace-capture")]
            trace_recorder: None,
        }
    }
}

enum SetupBackend<'a> {
    Windowed {
        renderer: &'a mut Renderer<'static>,
        window: &'a Arc<Window>,
    },
    #[cfg(all(
        any(feature = "headless", feature = "test-harness-gpu"),
        not(target_arch = "wasm32")
    ))]
    Headless {
        ctx: &'a mut lumina::HeadlessContext,
        pre_render: &'a mut Vec<PreRenderFn>,
    },
}

/// Context passed to the setup function (runs once after GPU initialization,
/// before the first build — in both windowed and headless PNG runs).
pub struct SetupContext<'a> {
    backend: SetupBackend<'a>,
    window_id: WindowId,
    window_manager: WindowManager,
    foreign_textures: ForeignTextureUpdater,
    #[cfg(feature = "trace-capture")]
    trace_recorder: Option<lumina_devtools::trace::TraceRecorderHandle>,
}

impl<'a> SetupContext<'a> {
    fn windowed(
        renderer: &'a mut Renderer<'static>,
        window: &'a Arc<Window>,
        window_id: WindowId,
        window_manager: WindowManager,
        foreign_textures: ForeignTextureUpdater,
        #[cfg(feature = "trace-capture")] trace_recorder: Option<
            lumina_devtools::trace::TraceRecorderHandle,
        >,
    ) -> Self {
        Self {
            backend: SetupBackend::Windowed { renderer, window },
            window_id,
            window_manager,
            foreign_textures,
            #[cfg(feature = "trace-capture")]
            trace_recorder,
        }
    }

    #[cfg(all(
        any(feature = "headless", feature = "test-harness-gpu"),
        not(target_arch = "wasm32")
    ))]
    pub(crate) fn headless(
        ctx: &'a mut lumina::HeadlessContext,
        pre_render: &'a mut Vec<PreRenderFn>,
        foreign_textures: ForeignTextureUpdater,
    ) -> Self {
        let window_manager = WindowManager::new();
        window_manager.mark_opened(WindowId::PRIMARY, String::new());
        Self {
            backend: SetupBackend::Headless { ctx, pre_render },
            window_id: WindowId::PRIMARY,
            window_manager,
            foreign_textures,
            #[cfg(feature = "trace-capture")]
            trace_recorder: None,
        }
    }

    /// Returns the opaque [`WindowId`] of the window being initialized.
    pub fn window_id(&self) -> WindowId {
        self.window_id
    }

    /// Returns a cloneable [`WindowManager`] handle for opening, focusing, or
    /// closing windows.
    pub fn windows(&self) -> WindowManager {
        self.window_manager.clone()
    }

    /// Queues creation of a secondary window from inside `on_setup`.
    ///
    /// The window materializes immediately after primary setup finishes and
    /// its [`WindowId`] is returned synchronously.
    pub fn open_window(
        &self,
        spec: WindowSpec,
        build: impl FnMut(&AppContext) -> View + 'static,
    ) -> WindowId {
        self.window_manager.open_window(spec, build)
    }

    /// Returns the active flight-recorder handle, if initialized before setup
    /// (for example via [`AppBuilder::trace_recorder`] or `trace-capture` without `devtools`).
    #[cfg(feature = "trace-capture")]
    pub fn trace_recorder(&self) -> Option<&lumina_devtools::trace::TraceRecorderHandle> {
        self.trace_recorder.as_ref()
    }

    /// Logical viewport dimensions `(width, height)` in logical pixels.
    pub fn size(&self) -> (f32, f32) {
        match &self.backend {
            SetupBackend::Windowed { window, .. } => {
                let size = window.inner_size();
                let scale = window.scale_factor() as f32;
                (size.width as f32 / scale, size.height as f32 / scale)
            }
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { ctx, .. } => ctx.logical_size(),
        }
    }

    /// Current display scale factor.
    pub fn scale_factor(&self) -> f32 {
        match &self.backend {
            SetupBackend::Windowed { window, .. } => window.scale_factor() as f32,
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { ctx, .. } => ctx.scale_factor(),
        }
    }

    /// Returns `true` when running headlessly without an OS window.
    pub fn is_headless(&self) -> bool {
        match &self.backend {
            SetupBackend::Windowed { .. } => false,
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { .. } => true,
        }
    }

    /// Shared access to the underlying [`Compositor`](lumina::Compositor).
    pub fn compositor(&self) -> &lumina::Compositor {
        match &self.backend {
            SetupBackend::Windowed { renderer, .. } => renderer.compositor(),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { ctx, .. } => ctx.compositor(),
        }
    }

    /// Shared access to the underlying GPU [`wgpu::Device`], available in both
    /// windowed and headless runs (for pre-creating custom pipelines or buffers
    /// used by [`GpuCanvas`](lumina::GpuCanvas)).
    pub fn device(&self) -> &wgpu::Device {
        match &self.backend {
            SetupBackend::Windowed { renderer, .. } => renderer.device(),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { ctx, .. } => ctx.device(),
        }
    }

    /// Cloned `Arc` handle to the underlying GPU [`wgpu::Device`], available
    /// in both windowed and headless runs so external renderers can retain
    /// device ownership across frames and resize textures on demand.
    pub fn device_arc(&self) -> Arc<wgpu::Device> {
        match &self.backend {
            SetupBackend::Windowed { renderer, .. } => renderer.device_arc(),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { ctx, .. } => ctx.device_arc(),
        }
    }

    /// Shared access to the underlying GPU [`wgpu::Queue`], available in both
    /// windowed and headless runs.
    pub fn queue(&self) -> &wgpu::Queue {
        match &self.backend {
            SetupBackend::Windowed { renderer, .. } => renderer.queue(),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { ctx, .. } => ctx.queue(),
        }
    }

    /// Cloned `Arc` handle to the underlying GPU [`wgpu::Queue`], available in
    /// both windowed and headless runs.
    pub fn queue_arc(&self) -> Arc<wgpu::Queue> {
        match &self.backend {
            SetupBackend::Windowed { renderer, .. } => renderer.queue_arc(),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { ctx, .. } => ctx.queue_arc(),
        }
    }

    /// Returns a cloneable [`ForeignTextureUpdater`] handle for swapping or
    /// releasing foreign texture views at runtime.
    pub fn foreign_textures(&self) -> ForeignTextureUpdater {
        self.foreign_textures.clone()
    }

    /// Registers a caller-owned `wgpu::TextureView` as a foreign texture for
    /// display inside [`foreign_viewport`](crate::foreign_viewport).
    ///
    /// Works in both windowed and headless runs. The texture must be
    /// single-sampled 2D with `TEXTURE_BINDING` usage and a linear-sampled
    /// format (`Rgba8UnormSrgb`, `Bgra8UnormSrgb`, or `Rgba16Float`).
    pub fn register_foreign_texture(
        &mut self,
        view: Arc<wgpu::TextureView>,
    ) -> Result<lumina::ForeignTextureId, lumina::ForeignTextureError> {
        match &mut self.backend {
            SetupBackend::Windowed { renderer, .. } => renderer.register_foreign_texture(view),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { ctx, .. } => ctx.register_foreign_texture(view),
        }
    }

    /// Replaces the `wgpu::TextureView` bound to an existing
    /// [`ForeignTextureId`](lumina::ForeignTextureId).
    pub fn update_foreign_texture(
        &mut self,
        id: lumina::ForeignTextureId,
        view: Arc<wgpu::TextureView>,
    ) -> Result<(), lumina::ForeignTextureError> {
        match &mut self.backend {
            SetupBackend::Windowed { renderer, .. } => renderer.update_foreign_texture(id, view),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { ctx, .. } => ctx.update_foreign_texture(id, view),
        }
    }

    /// Unregisters a previously registered foreign texture.
    ///
    /// In headless runs the underlying context releases foreign textures when
    /// dropped, so this is a no-op returning `Ok(())`.
    pub fn unregister_foreign_texture(
        &mut self,
        id: lumina::ForeignTextureId,
    ) -> Result<(), lumina::ForeignTextureError> {
        match &mut self.backend {
            SetupBackend::Windowed { renderer, .. } => renderer.unregister_foreign_texture(id),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { .. } => {
                tracing::debug!(
                    id = ?id,
                    "headless context releases foreign textures on drop; skipping explicit unregister"
                );
                Ok(())
            }
        }
    }

    /// Registers a pre-render callback invoked right before each frame
    /// composites, in both windowed and headless runs.
    ///
    /// Any [`wgpu::CommandBuffer`] returned is submitted ahead of Lumina's own
    /// render pass so foreign textures rendered by `callback` are visible on
    /// the same frame with automatic barrier ordering.
    pub fn on_pre_render<F>(&mut self, callback: F)
    where
        F: FnMut(&wgpu::Device, &wgpu::Queue) -> Option<wgpu::CommandBuffer> + 'static,
    {
        match &mut self.backend {
            SetupBackend::Windowed { renderer, .. } => renderer.on_pre_render(callback),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { pre_render, .. } => pre_render.push(Box::new(callback)),
        }
    }

    /// Mutable access to the underlying [`Compositor`](lumina::Compositor).
    pub fn compositor_mut(&mut self) -> &mut lumina::Compositor {
        match &mut self.backend {
            SetupBackend::Windowed { renderer, .. } => renderer.compositor_mut(),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { ctx, .. } => ctx.compositor_mut(),
        }
    }

    /// Sets the OpenType features every run in `family` is shaped with unless
    /// overridden on the run itself.
    pub fn set_family_default_features(
        &mut self,
        family: impl Into<String>,
        features: lumina::FontFeatures,
    ) -> Result<(), lumina::CompositorError> {
        match &mut self.backend {
            SetupBackend::Windowed { renderer, .. } => {
                renderer.set_family_default_features(family, features)
            }
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { ctx, .. } => ctx.set_family_default_features(family, features),
        }
    }

    /// Overrides display preferences axis-by-axis for this run.
    pub fn set_preference_overrides(&mut self, overrides: lumina::PreferenceOverrides) {
        match &mut self.backend {
            SetupBackend::Windowed { renderer, .. } => renderer.set_preference_overrides(overrides),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { ctx, .. } => ctx.set_preference_overrides(overrides),
        }
    }

    /// Returns the windowed [`Renderer`], or `None` when running headlessly.
    pub fn renderer(&mut self) -> Option<&mut Renderer<'static>> {
        match &mut self.backend {
            SetupBackend::Windowed { renderer, .. } => Some(renderer),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { .. } => None,
        }
    }

    /// Returns the OS [`Window`], or `None` when running headlessly.
    pub fn window(&self) -> Option<&Arc<Window>> {
        match &self.backend {
            SetupBackend::Windowed { window, .. } => Some(window),
            #[cfg(all(
                any(feature = "headless", feature = "test-harness-gpu"),
                not(target_arch = "wasm32")
            ))]
            SetupBackend::Headless { .. } => None,
        }
    }
}

#[cfg(all(feature = "test-harness", not(target_arch = "wasm32")))]
pub(crate) struct AppTestParts {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) scrollable: bool,
    pub(crate) direction: Option<lumina::Direction>,
    #[cfg(feature = "i18n")]
    pub(crate) locale: Option<crate::i18n::LocaleTag>,
    #[cfg(feature = "i18n")]
    pub(crate) catalog: Option<Arc<dyn crate::i18n::MessageCatalog>>,
    pub(crate) build_fn: Box<dyn FnMut(&AppContext) -> View>,
    #[cfg(feature = "overlays")]
    pub(crate) menu_bar_fn: Option<Box<dyn FnMut(&AppContext) -> Vec<crate::widgets::MenuBarItem>>>,
    #[cfg(feature = "overlays")]
    pub(crate) menu_bar_style: MenuBarStyle,
    pub(crate) command_fn: Option<Box<dyn FnMut(lumina::StandardCommand) -> bool>>,
    #[cfg(feature = "test-harness-gpu")]
    pub(crate) setup_fn: Option<Box<dyn FnOnce(&mut SetupContext)>>,
    #[cfg(feature = "test-harness-gpu")]
    pub(crate) background: Option<BackgroundSource>,
    pub(crate) shortcuts: Vec<ShortcutEntry>,
    pub(crate) actions: ActionRegistry,
    pub(crate) shortcut_interceptors: Vec<Box<dyn FnMut(Key, Modifiers) -> bool>>,
    pub(crate) key_event_fns: Vec<Box<dyn FnMut(Key, bool, Modifiers)>>,
    pub(crate) tick_fns: Vec<Box<dyn FnMut(f32)>>,
    pub(crate) after_tick_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    pub(crate) after_build_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    pub(crate) after_layout_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    pub(crate) frame_fns: Vec<Box<dyn FnMut(&ViewTree)>>,
    pub(crate) intervals: Vec<(Duration, Box<dyn FnMut()>)>,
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
    max_width: Option<u32>,
    max_height: Option<u32>,
    position: Option<(i32, i32)>,
    maximized: bool,
    resizable: Option<bool>,
    decorations: bool,
    transparent: bool,
    macos_chrome: Option<lumina::MacosWindowChrome>,
    window_attributes_fns:
        Vec<Box<dyn Fn(winit::window::WindowAttributes) -> winit::window::WindowAttributes>>,
    initial_windows: Vec<(WindowSpec, windows::BuildFn)>,
    close_policy: ClosePolicy,
    background: Option<BackgroundSource>,
    setup_fn: Option<Box<dyn FnOnce(&mut SetupContext)>>,
    build_fn: Option<Box<dyn FnMut(&AppContext) -> View>>,
    #[cfg(feature = "overlays")]
    menu_bar_fn: Option<Box<dyn FnMut(&AppContext) -> Vec<crate::widgets::MenuBarItem>>>,
    #[cfg(feature = "overlays")]
    menu_bar_style: MenuBarStyle,
    command_fn: Option<Box<dyn FnMut(lumina::StandardCommand) -> bool>>,
    shortcuts: Vec<ShortcutEntry>,
    actions: ActionRegistry,
    shortcut_interceptors: Vec<Box<dyn FnMut(Key, Modifiers) -> bool>>,
    #[cfg(not(target_arch = "wasm32"))]
    close_fn: Option<Box<dyn FnMut() -> bool>>,
    #[cfg(target_arch = "wasm32")]
    before_unload_fn: Option<Box<dyn FnMut() -> UnloadDecision>>,
    /// Whether `wasm32` installs the `window` `popstate` sentinel bridge into
    /// [`dispatch_back`](crate::dispatch_back). Defaults to `true`.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    browser_back_enabled: bool,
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
    direction: Option<lumina::Direction>,
    #[cfg(feature = "i18n")]
    locale: Option<crate::i18n::LocaleTag>,
    #[cfg(feature = "i18n")]
    catalog: Option<Arc<dyn crate::i18n::MessageCatalog>>,
    continuous_redraw: bool,
    /// Optional explicit target FPS for the profiler panel (defaults to the
    /// active monitor's refresh rate, or 60 fps if unavailable).
    profiler_target_fps: Option<f32>,
    /// Optional explicit WebSocket port for the embedded devtools server
    /// (defaults to `9229`, overridden by `LUMINA_DEVTOOLS_PORT` on desktop
    /// or `?devtools=...` on wasm32).
    #[cfg_attr(not(feature = "devtools"), allow(dead_code))]
    devtools_port: Option<u16>,
    /// Optional explicit WebSocket URL for the browser (wasm32) reverse-connect
    /// devtools client (overridden by `?devtools=...` in the page query string).
    #[cfg_attr(
        not(all(feature = "devtools", target_arch = "wasm32")),
        allow(dead_code)
    )]
    devtools_url: Option<String>,
    /// Optional flight-recorder ring buffer size in MiB (overridden by
    /// `LUMINA_TRACE_RING_MB` on native; default 16 MiB).
    #[cfg_attr(not(feature = "trace-capture"), allow(dead_code))]
    trace_ring_mb: Option<usize>,
    /// Optional custom flight-recorder configuration.
    #[cfg(feature = "trace-capture")]
    trace_config: Option<lumina_devtools::trace::TraceRingConfig>,
    /// Optional externally-installed flight-recorder handle (bring-your-own
    /// `tracing_subscriber`).
    #[cfg(feature = "trace-capture")]
    external_trace_recorder: Option<lumina_devtools::trace::TraceRecorderHandle>,
    /// Configurable Trace Scope hotkey (`Some(F10)` by default; `None` disables).
    #[cfg_attr(not(feature = "trace-capture"), allow(dead_code))]
    trace_hotkey: Option<Shortcut>,
    /// Optional host callbacks for the built-in `TraceScopePanel` overlay.
    #[cfg(feature = "trace-viewer")]
    trace_scope_callbacks: Option<crate::tools::TraceScopeCallbacks>,
    /// Optional customization config for the built-in `TraceScopePanel` overlay.
    #[cfg(feature = "trace-viewer")]
    trace_scope_config: Option<crate::tools::TraceScopeConfig>,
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
            max_width: None,
            max_height: None,
            position: None,
            maximized: false,
            resizable: None,
            decorations: true,
            transparent: false,
            macos_chrome: None,
            window_attributes_fns: Vec::new(),
            initial_windows: Vec::new(),
            close_policy: ClosePolicy::default(),
            background: None,
            setup_fn: None,
            build_fn: None,
            #[cfg(feature = "overlays")]
            menu_bar_fn: None,
            #[cfg(feature = "overlays")]
            menu_bar_style: MenuBarStyle::Platform,
            command_fn: None,
            shortcuts: Vec::new(),
            actions: ActionRegistry::new(),
            shortcut_interceptors: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            close_fn: None,
            #[cfg(target_arch = "wasm32")]
            before_unload_fn: None,
            browser_back_enabled: true,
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
            scrollable: false,
            direction: None,
            #[cfg(feature = "i18n")]
            locale: None,
            #[cfg(feature = "i18n")]
            catalog: None,
            continuous_redraw: false,
            profiler_target_fps: None,
            devtools_port: None,
            devtools_url: None,
            trace_ring_mb: None,
            #[cfg(feature = "trace-capture")]
            trace_config: None,
            #[cfg(feature = "trace-capture")]
            external_trace_recorder: None,
            trace_hotkey: Some(Shortcut::key_only(Key::F10)),
            #[cfg(feature = "trace-viewer")]
            trace_scope_callbacks: None,
            #[cfg(feature = "trace-viewer")]
            trace_scope_config: None,
            renderer_config: {
                let mut cfg = lumina::RendererConfig::default();
                cfg.blend_space = lumina::BlendSpace::Srgb;
                cfg
            },
        }
    }

    /// Sets the initial window size in logical pixels.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Enables or disables a transparent OS window and swapchain surface so
    /// frames with alpha below `1.0` let the desktop or HTML page show through.
    ///
    /// When enabled without an explicit [`background`](Self::background), the
    /// window clears to [`Color::TRANSPARENT`] instead of the active theme's
    /// opaque page background. When a [`background`](Self::background) is set,
    /// its alpha channel is preserved. Behind-window OS blur (vibrancy) is not
    /// enabled automatically.
    pub fn transparent(mut self, transparent: bool) -> Self {
        self.transparent = transparent;
        self.renderer_config.transparent = transparent;
        self
    }

    /// Configures native macOS window chrome (unified transparent titlebar,
    /// relocated traffic lights, behind-window vibrancy, and floating utility
    /// window styling) for the primary window.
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
    /// from the top-left of the primary window.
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

    /// Enables or disables native OS window decorations (titlebar and window
    /// borders). Defaults to `true`.
    ///
    /// Combine `.decorations(false)` with `.transparent(true)` and
    /// [`drag_window`](crate::drag_window) on a custom drag handle to build
    /// borderless floating palettes, HUDs, or launcher shells.
    pub fn decorations(mut self, decorations: bool) -> Self {
        self.decorations = decorations;
        self
    }

    /// Customizes the underlying `winit::window::WindowAttributes` before the
    /// OS window is created (window level such as `WindowLevel::AlwaysOnTop`,
    /// initial position, or platform extensions like
    /// `WindowAttributesExtMacOS::with_has_shadow`).
    ///
    /// Runs after the built-in title, size, resizable, decorations, and
    /// transparency settings. Multiple calls apply in registration order.
    ///
    /// To enable transparent rendering, prefer [`transparent`](Self::transparent)
    /// so both the OS window and the renderer's swapchain alpha mode are
    /// configured together.
    pub fn window_attributes(
        mut self,
        configure: impl Fn(winit::window::WindowAttributes) -> winit::window::WindowAttributes + 'static,
    ) -> Self {
        self.window_attributes_fns.push(Box::new(configure));
        self
    }

    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    pub(crate) fn configured_width(&self) -> u32 {
        self.width
    }

    #[cfg(all(feature = "test-harness-gpu", not(target_arch = "wasm32")))]
    pub(crate) fn configured_height(&self) -> u32 {
        self.height
    }

    #[cfg(all(feature = "test-harness", not(target_arch = "wasm32")))]
    pub(crate) fn into_test_parts(self) -> Option<AppTestParts> {
        let build_fn = self.build_fn?;
        Some(AppTestParts {
            width: self.width,
            height: self.height,
            scrollable: self.scrollable,
            direction: self.direction,
            #[cfg(feature = "i18n")]
            locale: self.locale,
            #[cfg(feature = "i18n")]
            catalog: self.catalog,
            build_fn,
            #[cfg(feature = "overlays")]
            menu_bar_fn: self.menu_bar_fn,
            #[cfg(feature = "overlays")]
            menu_bar_style: self.menu_bar_style,
            command_fn: self.command_fn,
            #[cfg(feature = "test-harness-gpu")]
            setup_fn: self.setup_fn,
            #[cfg(feature = "test-harness-gpu")]
            background: self.background,
            shortcuts: self.shortcuts,
            actions: self.actions,
            shortcut_interceptors: self.shortcut_interceptors,
            key_event_fns: self.key_event_fns,
            tick_fns: self.tick_fns,
            after_tick_fns: self.after_tick_fns,
            after_build_fns: self.after_build_fns,
            after_layout_fns: self.after_layout_fns,
            frame_fns: self.frame_fns,
            intervals: self.intervals,
        })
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

    /// Declares an additional secondary window to open at startup alongside the
    /// primary window.
    ///
    /// May be called multiple times to open several windows at launch. Shared
    /// [`Signal`]s captured by both build closures synchronize across windows
    /// automatically, while per-window ambient state (`viewport()`, overlays,
    /// scroll containers, `component()` scopes) stays isolated per window.
    ///
    /// Ignored during single-window headless PNG capture (`--snap`) and on
    /// `wasm32` (single-canvas browser tabs).
    pub fn with_window(
        mut self,
        spec: WindowSpec,
        build: impl FnMut(&AppContext) -> View + 'static,
    ) -> Self {
        self.initial_windows.push((spec, Box::new(build)));
        self
    }

    /// Sets the application's [`ClosePolicy`] controlling whether closing
    /// [`WindowId::PRIMARY`] exits immediately
    /// ([`ClosePolicy::ExitOnPrimaryClose`], the default) or waits until the
    /// last open window closes ([`ClosePolicy::ExitWhenAllClosed`]).
    pub fn close_policy(mut self, policy: ClosePolicy) -> Self {
        self.close_policy = policy;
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

    /// Sets the requested output color gamut for the window swapchain.
    ///
    /// Defaults to [`ColorGamut::Srgb`](lumina::ColorGamut::Srgb). Pass
    /// [`ColorGamut::DisplayP3`](lumina::ColorGamut::DisplayP3) to negotiate a
    /// wide-gamut SDR swapchain (Metal, Vulkan/Wayland, DX12 scRGB, WebGPU) so
    /// [`Color::display_p3`](lumina::Color::display_p3) colors render at full
    /// P3 saturation without enabling the engine's `hdr` feature.
    ///
    /// Because wide-gamut compositing runs in linear extended sRGB
    /// (`Rgba16Float`) so negative/extended channels survive unclipped, calling
    /// `.color_gamut(ColorGamut::DisplayP3)` also switches the compositing
    /// blend space to [`BlendSpace::Linear`](lumina::BlendSpace::Linear).
    /// Falls back cleanly to sRGB on sRGB-only displays.
    pub fn color_gamut(mut self, gamut: lumina::ColorGamut) -> Self {
        self.renderer_config.color_gamut = gamut;
        if gamut.is_wide() {
            self.renderer_config.blend_space = lumina::BlendSpace::Linear;
        }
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
    /// The default is what the platform's own text does
    /// ([`GlyphHinting::platform`](lumina::GlyphHinting::platform)).
    /// [`GlyphHinting::Hinted`](lumina::GlyphHinting::Hinted) runs each font's
    /// hinting, which keeps small text crisp on a 1x screen such as the Steam
    /// Deck's. [`GlyphHinting::Unhinted`](lumina::GlyphHinting::Unhinted) keeps
    /// outlines as designed: softer at small sizes on a 1x screen, and the
    /// same shape at every size, so text keeps its form while its size
    /// animates and lines up with scalable text. At 2x the two are hard to
    /// tell apart.
    /// [`GlyphHinting::SmallWholeSizes`](lumina::GlyphHinting::SmallWholeSizes),
    /// the default on macOS, hints only the small sizes macOS itself does.
    pub fn glyph_hinting(mut self, hinting: lumina::GlyphHinting) -> Self {
        self.renderer_config.glyph_hinting = Some(hinting);
        self
    }

    /// Sets whether text is drawn heavier than its fonts' outlines.
    ///
    /// The default is what the platform's own text does
    /// ([`GlyphDilation::platform`](lumina::GlyphDilation::platform)). On
    /// macOS that is [`GlyphDilation::ByInkAndSize`](lumina::GlyphDilation::ByInkAndSize),
    /// the thickening macOS calls font smoothing, which the text of other
    /// apps there has unless they turn it off: an eighth more weight for
    /// dark text and a third more for white at reading sizes.
    /// [`GlyphDilation::Undilated`](lumina::GlyphDilation::Undilated), the
    /// default everywhere else, draws outlines as designed; choose it on
    /// macOS for the thinner text of an app that turns smoothing off, or
    /// `ByInkAndSize` elsewhere for a Mac's weight on every platform.
    pub fn glyph_dilation(mut self, dilation: lumina::GlyphDilation) -> Self {
        self.renderer_config.glyph_dilation = Some(dilation);
        self
    }

    /// Sets the platform contrast and gamma curve applied to monochrome text
    /// coverage.
    ///
    /// The default is what the platform's own text does
    /// ([`GlyphContrast::platform`](lumina::GlyphContrast::platform)). On
    /// Windows that is [`GlyphContrast::DirectWrite`](lumina::GlyphContrast::DirectWrite),
    /// DirectWrite's grayscale contrast enhancement and gamma-1.8 curve, which
    /// lifts light-on-dark text to match native Windows apps while keeping
    /// black-on-white near plain weight.
    /// [`GlyphContrast::Unadjusted`](lumina::GlyphContrast::Unadjusted), the
    /// default elsewhere, blends coverage as rasterized.
    pub fn glyph_contrast(mut self, contrast: lumina::GlyphContrast) -> Self {
        self.renderer_config.glyph_contrast = Some(contrast);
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

    /// Sets the target FPS used by the F9 profiler panel's budget line and
    /// color thresholds (e.g. `120.0` for ProMotion or `30.0` for power-saving
    /// targets). When unset, the runner reads the window's display refresh
    /// rate and falls back to `60.0`.
    ///
    /// Has no effect when built without the `profiler` feature, so callers do
    /// not need `#[cfg(feature = "profiler")]` guards on their builder chain.
    pub fn profiler_target_fps(mut self, fps: f32) -> Self {
        self.profiler_target_fps = Some(fps.max(1.0));
        self
    }

    /// Sets the WebSocket port for the embedded devtools transport (default: `9229`).
    ///
    /// - **Desktop:** starts `DevToolsServer` listening on `127.0.0.1:<port>`.
    ///   Overridden by the `LUMINA_DEVTOOLS_PORT` environment variable when set
    ///   to a valid `u16` (including `0` for an OS-assigned ephemeral port).
    /// - **Web (`wasm32`):** sets the default port that `WasmDevToolsClient`
    ///   dials on `ws://127.0.0.1:<port>` to attach to a listening desktop tool
    ///   such as Lumina Builder's **Listen for Browser** mode. Overridden by
    ///   [`devtools_url`](Self::devtools_url) or the page's `?devtools=...`
    ///   query parameter.
    ///
    /// Has no effect when built without the `devtools` feature, so callers do
    /// not need `#[cfg(feature = "devtools")]` guards on their builder chain.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// lumina_ui::app("My App")
    ///     .devtools_port(9230)
    ///     .build(|_cx| lumina_ui::layout::label("Hello").build())
    ///     .run()?;
    /// # Ok::<(), lumina_ui::AppRunError>(())
    /// ```
    pub fn devtools_port(mut self, port: u16) -> Self {
        self.devtools_port = Some(port);
        self
    }

    /// Sets the WebSocket URL that a browser (`wasm32`) build dials to attach
    /// to a listening desktop inspector such as Lumina Builder's **Listen for
    /// Browser** mode (for example `"ws://127.0.0.1:9229"` or
    /// `"wss://inspect.example.com"`).
    ///
    /// Precedence on `wasm32` is `?devtools=<port|url|off>` in the page query
    /// string, then `devtools_url`, then `ws://127.0.0.1:<devtools_port|9229>`.
    /// Passing `?devtools=off` (or `0` / `false`) in the browser URL disables
    /// connecting without rebuilding.
    ///
    /// Has no effect on desktop or when built without the `devtools` feature.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// lumina_ui::app("My Web App")
    ///     .devtools_url("ws://127.0.0.1:9230")
    ///     .build(|_cx| lumina_ui::layout::label("Hello").build())
    ///     .run()?;
    /// # Ok::<(), lumina_ui::AppRunError>(())
    /// ```
    pub fn devtools_url(mut self, url: impl Into<String>) -> Self {
        self.devtools_url = Some(url.into());
        self
    }

    /// Sets the in-memory ring buffer budget (in MiB, minimum 1) for the
    /// built-in binary trace flight recorder (`F10` / `LUMINA_TRACE_OUT`).
    ///
    /// Has no effect when built without the `trace-capture` (or `trace-viewer`)
    /// feature, so callers do not need `#[cfg]` guards on their builder chain.
    pub fn trace_ring_mb(mut self, mb: usize) -> Self {
        self.trace_ring_mb = Some(mb.max(1));
        self
    }

    /// Configures the built-in flight-recorder hotkey (default: `F10`).
    ///
    /// Pass `None` to disable the built-in hotkey (for example in apps that
    /// trigger Trace Scope from a menu item or bind `F10` for their own use).
    /// When enabled, the binding is also registered under [`ACTION_TRACE_SCOPE`]
    /// in the app's [`ActionRegistry`] so users can remap it at runtime.
    pub fn trace_hotkey(mut self, shortcut: Option<Shortcut>) -> Self {
        self.trace_hotkey = shortcut;
        self
    }

    /// Provides a full [`TraceRingConfig`](crate::TraceRingConfig) for the
    /// built-in flight recorder (ring size, target filters, spike auto-triggers,
    /// and target FPS).
    #[cfg(feature = "trace-capture")]
    pub fn trace_config(mut self, config: lumina_devtools::trace::TraceRingConfig) -> Self {
        self.trace_config = Some(config);
        self
    }

    /// Attaches an externally-installed [`TraceRecorderHandle`](crate::TraceRecorderHandle)
    /// when your application initializes its own `tracing_subscriber` stack
    /// (e.g. Sentry, OpenTelemetry, or custom file logging).
    ///
    /// When set, `App::run` and `DevToolsServer` reuse this handle directly
    /// without attempting to initialize a global `tracing_subscriber`.
    #[cfg(feature = "trace-capture")]
    pub fn trace_recorder(mut self, recorder: lumina_devtools::trace::TraceRecorderHandle) -> Self {
        self.external_trace_recorder = Some(recorder);
        self
    }

    /// Registers custom Save/Export/View-selection callbacks on the built-in
    /// in-app [`TraceScopePanel`](crate::TraceScopePanel) overlay.
    #[cfg(feature = "trace-viewer")]
    pub fn trace_scope_callbacks(mut self, callbacks: crate::tools::TraceScopeCallbacks) -> Self {
        self.trace_scope_callbacks = Some(callbacks);
        self
    }

    /// Configures lens visibility, redaction defaults, and custom analyzer
    /// rules for the built-in in-app [`TraceScopePanel`](crate::TraceScopePanel)
    /// overlay.
    #[cfg(feature = "trace-viewer")]
    pub fn trace_scope_config(mut self, config: crate::tools::TraceScopeConfig) -> Self {
        self.trace_scope_config = Some(config);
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

    /// Declares the application's menu bar once for every platform.
    ///
    /// The closure runs inside a reactive [`Effect`]: any [`Signal`] read
    /// inside it re-runs only the menu bar when that signal changes.
    ///
    /// - Under [`MenuBarStyle::Platform`] (the default), macOS installs the
    ///   menus into the native screen-top bar (merged with the standard App,
    ///   Edit, and Window menus and updated via targeted `muda` diffs) and
    ///   renders no in-window bar; Windows, Linux, and web render a drawn
    ///   [`MenuBar`](crate::MenuBar) above the root view.
    /// - Under [`MenuBarStyle::Drawn`], the drawn bar renders above the root
    ///   view on every platform, macOS included.
    ///
    /// Every item's `.shortcut(...)` is a live accelerator binding on every
    /// platform, not just a display label. If a shortcut is also registered
    /// with [`AppBuilder::shortcut`] or [`AppBuilder::global_shortcut`], the
    /// menu item takes precedence and a warning is logged naming both.
    #[cfg(feature = "overlays")]
    pub fn menu_bar(
        mut self,
        f: impl FnMut(&AppContext) -> Vec<crate::widgets::MenuBarItem> + 'static,
    ) -> Self {
        self.menu_bar_fn = Some(Box::new(f));
        self
    }

    /// Selects whether [`AppBuilder::menu_bar`] uses the native macOS
    /// screen-top bar ([`MenuBarStyle::Platform`], default) or always draws
    /// the in-window [`MenuBar`](crate::MenuBar) ([`MenuBarStyle::Drawn`]).
    #[cfg(feature = "overlays")]
    pub fn menu_bar_style(mut self, style: MenuBarStyle) -> Self {
        self.menu_bar_style = style;
        self
    }

    /// Registers an application-level fallback handler for
    /// [`StandardCommand`](lumina::StandardCommand) values (such as document
    /// Undo/Redo/Cut/Copy/Paste/Select All) that no focused view or ancestor
    /// consumed.
    ///
    /// Return `true` if the application handled the command.
    pub fn on_command(mut self, f: impl FnMut(lumina::StandardCommand) -> bool + 'static) -> Self {
        self.command_fn = Some(Box::new(f));
        self
    }

    /// Attaches a shared [`ActionRegistry`] before registering `.action(...)` commands.
    ///
    /// Sharing the registry lets your UI read live bindings (for menus, tooltips,
    /// and a keybindings editor) and mutate them at runtime while the app runner
    /// dispatches against the same table.
    pub fn with_actions(mut self, actions: ActionRegistry) -> Self {
        self.actions = actions;
        self
    }

    /// Registers a named, user-remappable command backed by the app's [`ActionRegistry`].
    pub fn action(mut self, spec: ActionSpec, handler: impl FnMut() + 'static) -> Self {
        let id = spec.id;
        let global = spec.global;
        let name = spec.display_name.clone();
        let fallback_shortcut = spec
            .default_shortcut
            .clone()
            .unwrap_or_else(|| Shortcut::key_only(Key::F12));
        self.actions.register(spec);
        self.shortcuts.push(ShortcutEntry {
            action_id: Some(id),
            shortcut: fallback_shortcut,
            name,
            handler: Box::new(handler),
            global,
        });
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
            action_id: None,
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
            action_id: None,
            shortcut,
            name: name.to_string(),
            handler: Box::new(handler),
            global: true,
        });
        self
    }

    /// Registers a close handler that can prevent the window from closing.
    ///
    /// It is asked when the user closes the window, when the app calls
    /// [`request_close`], and on macOS when the user chooses Quit or presses
    /// `⌘Q` from the default application menu. Return `true` to allow the
    /// close, `false` to cancel it. If no handler is registered, the window
    /// closes immediately.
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

    /// Registers a non-interactive guard for the browser's `beforeunload` event.
    ///
    /// On `wasm32`, this closure runs synchronously when the user tries to
    /// close or navigate away from the tab. Returning [`UnloadDecision::Prompt`]
    /// asks the browser to show its native "Leave site?" confirmation dialog;
    /// returning [`UnloadDecision::Allow`] lets the navigation proceed silently.
    ///
    /// Unlike [`on_close`](Self::on_close), `beforeunload` cannot display custom
    /// UI, run async work, or report whether the user chose "Stay" or "Leave".
    /// Keep the closure pure and side-effect free (do not clear drafts or tear
    /// down state here). On native targets this is a no-op; use
    /// [`on_close`](Self::on_close) for interactive close confirmation.
    #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
    pub fn on_before_unload(mut self, f: impl FnMut() -> UnloadDecision + 'static) -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            self.before_unload_fn = Some(Box::new(f));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = f;
        }
        self
    }

    /// Controls whether the browser's Back button (`popstate`) routes into
    /// [`dispatch_back`](crate::dispatch_back) on `wasm32` (default: `true`).
    ///
    /// When enabled, the `wasm32` runner arms a single `"__lumina_back"`
    /// history sentinel whenever a dismissible overlay or active back handler
    /// is mounted ([`has_back_targets`](crate::has_back_targets)). Pressing
    /// Back dismisses the topmost overlay or pops the innermost navigation
    /// scope; when nothing remains to handle, the sentinel is released and
    /// `history.back()` forwards once so the user is never trapped on the page.
    ///
    /// Pass `false` for web applications that manage `window.history` or URL
    /// routing themselves. No-op on native targets.
    pub fn browser_back(mut self, enabled: bool) -> Self {
        self.browser_back_enabled = enabled;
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
    /// Note: on macOS with [`MenuBarStyle::Platform`], a key chord bound on an
    /// active native menu item is claimed by AppKit before the window receives
    /// the key press, so `on_key_event` sees only the matching release event
    /// (`pressed == false`) for that chord.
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

    /// Registers a dynamic shortcut-key interceptor that runs on key presses
    /// before non-global [`shortcut`](Self::shortcut) bindings (after tree
    /// consumption, global shortcuts, and text-input IME checks).
    ///
    /// Return `true` to claim the key press and suppress subsequent
    /// interceptors and static shortcuts; return `false` to let dispatch
    /// continue normally.
    pub fn on_shortcut_key(mut self, f: impl FnMut(Key, Modifiers) -> bool + 'static) -> Self {
        self.shortcut_interceptors.push(Box::new(f));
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

    /// Sets whether the app's root content is wrapped in a vertical scroll
    /// container (default: `false`).
    ///
    /// Leave disabled (the default) for apps using [`page`](crate::page),
    /// [`NavigationStack`](crate::NavigationStack), [`sidebar_layout`](crate::sidebar_layout),
    /// [`list_detail`](crate::list_detail), custom [`scroll_view`](crate::scroll_view)s,
    /// or full-window layouts. Enable `.scroll(true)` for simple bare stacks
    /// whose content can grow taller than the window without a `page()` or
    /// `scroll_view()` wrapper.
    pub fn scroll(mut self, enabled: bool) -> Self {
        self.scrollable = enabled;
        self
    }

    /// Sets the root layout and text direction for the application.
    ///
    /// Propagates the direction to both the ambient [`current_direction`](crate::current_direction)
    /// scope during view building and the root `View`'s [`Style::direction`](lumina::Style::direction).
    /// Defaults to left-to-right when unset (or follows the active locale's
    /// CLDR script direction when an `i18n` locale is configured).
    pub fn direction(mut self, direction: lumina::Direction) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Sets the initial BCP-47 locale for the application (e.g., `"de-DE"`,
    /// `"ja-JP-u-ca-japanese"`, `"ar-SA-u-ca-islamic-umalqura"`).
    ///
    /// Installs the locale into [`crate::i18n`] before the first build. When
    /// [`direction`](Self::direction) is not explicitly pinned, the root layout
    /// direction automatically follows the active locale's CLDR script
    /// directionality (including runtime switches between LTR and RTL locales).
    /// Invalid tags log a warning and leave the locale unchanged.
    #[cfg(feature = "i18n")]
    pub fn locale(mut self, tag: impl AsRef<str>) -> Self {
        match crate::i18n::LocaleTag::parse(tag.as_ref()) {
            Ok(parsed) => self.locale = Some(parsed),
            Err(err) => {
                tracing::warn!(target: "lumina_ui::i18n", %err, "ignoring invalid AppBuilder::locale");
            }
        }
        self
    }

    /// Sets the initial validated [`LocaleTag`](crate::i18n::LocaleTag) for the
    /// application.
    #[cfg(feature = "i18n")]
    pub fn locale_tag(mut self, locale: crate::i18n::LocaleTag) -> Self {
        self.locale = Some(locale);
        self
    }

    /// Auto-detects the operating-system or browser locale via
    /// [`LocaleTag::system`](crate::i18n::LocaleTag::system) and installs it as
    /// the application's initial locale.
    #[cfg(feature = "i18n")]
    pub fn system_locale(mut self) -> Self {
        self.locale = Some(crate::i18n::LocaleTag::system());
        self
    }

    /// Installs a [`MessageCatalog`](crate::i18n::MessageCatalog) (such as
    /// [`MapCatalog`](crate::i18n::MapCatalog) or `FluentCatalog` with the
    /// `fluent` feature) before the first build.
    #[cfg(feature = "i18n")]
    pub fn catalog(mut self, catalog: Arc<dyn crate::i18n::MessageCatalog>) -> Self {
        self.catalog = Some(catalog);
        self
    }

    /// Runs the application.
    ///
    /// On desktop, if `--snap <path>` (or `LUMINA_CAPTURE_PNG=<path>`) is
    /// passed, renders directly to PNG via `render_to_png` (requires the
    /// `headless` feature) without opening a window and returns immediately. Otherwise blocks
    /// until the window is closed, then returns `Ok(())` — or an
    /// [`AppRunError`] if the event loop, window, or renderer failed to start.
    /// On web, it sets up the event loop and returns `Ok(())` immediately;
    /// startup errors there surface through the browser console.
    pub fn run(self) -> Result<(), AppRunError> {
        #[cfg(all(
            not(feature = "devtools"),
            not(feature = "trace-capture"),
            not(target_arch = "wasm32"),
            not(target_os = "android"),
            not(target_os = "ios")
        ))]
        {
            use std::str::FromStr;
            use tracing_subscriber::filter::{LevelFilter, Targets};
            use tracing_subscriber::prelude::*;

            let filter = std::env::var("RUST_LOG")
                .ok()
                .and_then(|s| Targets::from_str(&s).ok())
                .unwrap_or_else(|| Targets::new().with_default(LevelFilter::WARN));
            let _ = tracing_subscriber::registry()
                .with(tracing_subscriber::fmt::layer())
                .with(filter)
                .try_init();
        }
        #[cfg(target_arch = "wasm32")]
        console_error_panic_hook::set_once();

        #[cfg(all(
            feature = "headless",
            not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
        ))]
        if let Some(snap) = headless::SnapConfig::from_args_and_env()? {
            return self.run_headless(snap);
        }

        // Disable winit's built-in macOS menu so `MacOsAppMenu` can install an
        // equivalent app menu whose Quit / ⌘Q item routes through `on_close`
        // instead of AppKit's direct `terminate:`.
        #[cfg(target_os = "macos")]
        let event_loop = {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            EventLoop::builder().with_default_menu(false).build()?
        };
        #[cfg(target_os = "ios")]
        lumina::platform::ios::install_scene_lifecycle_bridge();

        #[cfg(not(target_os = "macos"))]
        let event_loop = EventLoop::new()?;

        self.run_with_event_loop(event_loop)
    }

    /// Runs the application inside an Android activity.
    ///
    /// Android loads apps as a `cdylib` and invokes `android_main(app: AndroidApp)`
    /// instead of `fn main()`. Pass that [`AndroidApp`] here to drive the same
    /// reactive app runner — including `suspended()` and re-entrant `resumed()`
    /// GPU surface lifecycle — on Android.
    #[cfg(target_os = "android")]
    pub fn run_android(self, app: AndroidApp) -> Result<(), AppRunError> {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        let event_loop = EventLoop::builder().with_android_app(app).build()?;
        self.run_with_event_loop(event_loop)
    }

    fn run_with_event_loop(self, event_loop: EventLoop<()>) -> Result<(), AppRunError> {
        #[cfg(feature = "i18n")]
        {
            if let Some(locale) = self.locale {
                crate::i18n::set_locale_tag(locale);
            }
            if let Some(catalog) = self.catalog {
                crate::i18n::set_catalog(catalog);
            }
        }
        #[cfg(feature = "trace-capture")]
        let (trace_recorder, trace_ring_config): (
            Option<lumina_devtools::trace::TraceRecorderHandle>,
            lumina_devtools::trace::TraceRingConfig,
        ) = {
            let mut ring_cfg = self.trace_config.unwrap_or_else(|| {
                lumina_devtools::trace::TraceRingConfig::default().with_app_name(self.title.clone())
            });
            if ring_cfg.app_name == "lumina-app" {
                ring_cfg.app_name = self.title.clone();
            }
            if let Some(fps) = self.profiler_target_fps {
                ring_cfg = ring_cfg.with_target_fps(fps);
            }
            let mb_override = {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    std::env::var("LUMINA_TRACE_RING_MB")
                        .ok()
                        .and_then(|s| s.parse::<usize>().ok())
                        .or(self.trace_ring_mb)
                }
                #[cfg(target_arch = "wasm32")]
                {
                    self.trace_ring_mb
                }
            };
            if let Some(mb) = mb_override {
                ring_cfg = ring_cfg.with_ring_mb(mb);
            }

            if let Some(external) = self.external_trace_recorder {
                (Some(external), ring_cfg)
            } else {
                #[cfg(all(
                    feature = "devtools",
                    not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
                ))]
                {
                    (None, ring_cfg)
                }
                #[cfg(not(all(
                    feature = "devtools",
                    not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
                )))]
                {
                    #[cfg(not(any(
                        target_arch = "wasm32",
                        target_os = "android",
                        target_os = "ios"
                    )))]
                    {
                        use std::str::FromStr;
                        use tracing_subscriber::filter::{LevelFilter, Targets};
                        use tracing_subscriber::prelude::*;

                        let (ring_layer, handle) =
                            lumina_devtools::trace::TraceRingLayer::new(ring_cfg.clone());
                        let filter = std::env::var("RUST_LOG")
                            .ok()
                            .and_then(|s| Targets::from_str(&s).ok())
                            .unwrap_or_else(|| Targets::new().with_default(LevelFilter::WARN));
                        let _ = tracing_subscriber::registry()
                            .with(ring_layer)
                            .with(tracing_subscriber::fmt::layer().with_filter(filter))
                            .try_init();
                        (Some(handle), ring_cfg)
                    }
                    #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))]
                    {
                        (
                            lumina_devtools::trace::install_flight_recorder(ring_cfg.clone()).ok(),
                            ring_cfg,
                        )
                    }
                }
            }
        };

        #[cfg(feature = "trace-capture")]
        let trace_hotkey_enabled = if let Some(ref hotkey) = self.trace_hotkey {
            let spec = ActionSpec::new(ACTION_TRACE_SCOPE, "Trace Scope")
                .category("Diagnostics")
                .default_shortcut(hotkey.clone())
                .global(true);
            self.actions.register(spec);
            true
        } else {
            false
        };

        let build_fn = Rc::new(RefCell::new(self.build_fn.ok_or(AppRunError::NotBuilt)?));
        if self.continuous_redraw {
            event_loop.set_control_flow(ControlFlow::Poll);
        } else {
            // Wait mode: the event loop sleeps when idle instead of busy-polling.
            // ActivityState.needs_frame() wakes it via request_redraw() only when
            // there is actual work to do (input, signal changes, animations).
            event_loop.set_control_flow(ControlFlow::Wait);
        }

        let window_manager = WindowManager::new();

        // Main-thread callback channel for background tasks (desktop only)
        #[cfg(not(target_arch = "wasm32"))]
        let (main_tx, main_rx) = std::sync::mpsc::channel();
        #[cfg(not(target_arch = "wasm32"))]
        let proxy = event_loop.create_proxy();
        #[cfg(not(target_arch = "wasm32"))]
        {
            window_manager.set_event_loop_proxy(proxy.clone());
            let wake_proxy = proxy.clone();
            lumina::set_task_waker(Some(std::sync::Arc::new(move || {
                let _ = wake_proxy.send_event(());
            })));
        }
        #[cfg(not(target_arch = "wasm32"))]
        let main_thread_sender = MainThreadSender {
            tx: main_tx,
            proxy: Some(proxy),
        };

        let shortcut_registry = build_shortcut_registry(&self.shortcuts);

        // Hoist `now` so `start_time` and the per-interval `next_wake`
        // values share the same reference instant — keeps the first
        // fire of every registered interval anchored to runner startup.
        let now = Instant::now();

        let primary_ambient = crate::window_scope::default_ambient();
        let scroll_signal = {
            let _ambient = crate::window_scope::enter_ambient(&primary_ambient);
            register_root_scroller(self.scrollable)
        };

        let primary_session = WindowSession {
            title: self.title.clone(),
            width: self.width,
            height: self.height,
            min_width: self.min_width,
            min_height: self.min_height,
            max_width: self.max_width,
            max_height: self.max_height,
            position: self.position,
            maximized: self.maximized,
            resizable: self.resizable,
            decorations: self.decorations,
            transparent: self.transparent,
            macos_chrome: self.macos_chrome,
            window_attributes_fns: self.window_attributes_fns,
            background: self.background,
            setup_fn: self.setup_fn,
            build_fn,
            command_fn: None,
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
            renderer_config: self.renderer_config,
            scroll_signal,
            direction: self.direction,
            continuous_redraw: self.continuous_redraw,
            foreign_textures: ForeignTextureUpdater::default(),
            ambient: primary_ambient,
            pacer: FramePacer::new(now),
            last_timer_tick: None,
            animations_active: false,
            has_continuous_animations: false,
            ime_active: false,
            reveal_insets: lumina::api::SafeAreaInsets::ZERO,
            reveal_focused: None,
            last_blink_phase: false,
            pending_resize: None,
            rendering: false,
            is_focused: false,
            window: None,
            active_window: Rc::new(RefCell::new(None)),
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,
            shared_on_complete: None,
            pending_view: Rc::new(RefCell::new(None)),
            needs_rebuild: Rc::new(Cell::new(false)),
            wake_requested: Rc::new(Cell::new(false)),
            _build_effect: None,
        };

        let mut sessions = HashMap::new();
        sessions.insert(WindowId::PRIMARY, primary_session);

        let intervals: Vec<IntervalCallback> = self
            .intervals
            .into_iter()
            .map(|(interval, f)| IntervalCallback {
                interval,
                next_wake: now + interval,
                f,
            })
            .collect();

        #[cfg(target_arch = "wasm32")]
        let before_unload_guard = self
            .before_unload_fn
            .and_then(install_before_unload_listener);

        let runner = RunnerState {
            app_title: self.title,
            sessions,
            winit_to_id: HashMap::new(),
            window_order: vec![WindowId::PRIMARY],
            initial_windows: self.initial_windows,
            close_policy: self.close_policy,
            window_manager,
            focused_window: WindowId::PRIMARY,
            devtools_target: WindowId::PRIMARY,
            started: false,
            #[cfg(feature = "overlays")]
            menu_bar_fn: self.menu_bar_fn.map(|f| Rc::new(RefCell::new(f))),
            #[cfg(feature = "overlays")]
            menu_bar_style: self.menu_bar_style,
            #[cfg(feature = "overlays")]
            drawn_menu_items: Rc::new(RefCell::new(Vec::new())),
            #[cfg(feature = "overlays")]
            drawn_menu_revision: Signal::new(0u64),
            #[cfg(feature = "overlays")]
            menu_shortcuts: Rc::new(RefCell::new(Vec::new())),
            #[cfg(feature = "overlays")]
            warned_menu_collisions: Rc::new(RefCell::new(std::collections::HashSet::new())),
            #[cfg(feature = "overlays")]
            _menu_bar_effect: None,
            command_fn: self.command_fn,
            shortcuts: self.shortcuts,
            actions: self.actions,
            shortcut_interceptors: self.shortcut_interceptors,
            shortcut_registry,
            intervals,
            start_time: now,
            #[cfg(not(target_arch = "wasm32"))]
            startup_error: None,
            #[cfg(not(target_arch = "wasm32"))]
            main_thread_sender,
            #[cfg(not(target_arch = "wasm32"))]
            main_thread_rx: main_rx,
            #[cfg(all(
                feature = "devtools",
                not(any(target_os = "android", target_os = "ios"))
            ))]
            devtools: None,
            #[cfg(all(
                feature = "devtools",
                not(any(target_os = "android", target_os = "ios"))
            ))]
            devtools_port: self.devtools_port,
            #[cfg(all(feature = "devtools", target_arch = "wasm32"))]
            devtools_url: self.devtools_url,
            #[cfg(all(
                feature = "devtools",
                not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
            ))]
            devtools_wake_pending: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            #[cfg(all(
                feature = "devtools",
                not(any(target_os = "android", target_os = "ios"))
            ))]
            pending_frame_capture: Arc::new(std::sync::Mutex::new(None)),
            #[cfg(all(
                feature = "devtools",
                not(any(target_os = "android", target_os = "ios"))
            ))]
            devtools_highlight: devtools_highlight::DevToolsHighlightState::new(),
            #[cfg(all(feature = "devtools", feature = "inspector"))]
            last_broadcast_selection: None,
            #[cfg(any(feature = "inspector", feature = "devtools"))]
            inspector_consumed_press: false,
            #[cfg(feature = "inspector")]
            inspector: lumina::Inspector::new(),
            #[cfg(feature = "inspector")]
            inspector_panel: crate::tools::InspectorPanel::new(),
            #[cfg(feature = "profiler")]
            profiler_panel: {
                let mut panel = crate::tools::ProfilerPanel::new();
                if let Some(fps) = self.profiler_target_fps {
                    panel.set_target_fps(fps);
                }
                #[cfg(not(target_arch = "wasm32"))]
                if std::env::var("LUMINA_PROFILER")
                    .is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                {
                    panel.set_visible(true);
                }
                panel
            },
            #[cfg(all(feature = "profiler", not(target_arch = "wasm32")))]
            profiler_target_fps_override: self.profiler_target_fps.is_some(),
            #[cfg(feature = "trace-capture")]
            trace_recorder,
            #[cfg(feature = "trace-capture")]
            trace_ring_config,
            #[cfg(feature = "trace-capture")]
            trace_hotkey_enabled,
            #[cfg(feature = "trace-viewer")]
            trace_scope_panel: {
                let mut panel = crate::tools::TraceScopePanel::new();
                if let Some(cfg) = self.trace_scope_config {
                    panel.set_config(cfg);
                }
                if let Some(cbs) = self.trace_scope_callbacks {
                    panel.set_callbacks(cbs);
                }
                panel
            },
            #[cfg(target_os = "macos")]
            macos_app_menu: Rc::new(RefCell::new(None)),
            #[cfg(target_arch = "wasm32")]
            web_pending_init: Rc::new(RefCell::new(None)),
            #[cfg(target_arch = "wasm32")]
            _before_unload_guard: before_unload_guard,
            #[cfg(target_arch = "wasm32")]
            browser_back_enabled: self.browser_back_enabled,
            #[cfg(target_arch = "wasm32")]
            web_browser_back: None,
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut runner = runner;
            let run_result = event_loop.run_app(&mut runner);
            lumina::set_task_waker(None);
            #[cfg(feature = "trace-capture")]
            if let Ok(path) = std::env::var("LUMINA_TRACE_OUT")
                && !path.is_empty()
                && let Some(ref recorder) = runner.trace_recorder
                && let Err(err) = recorder.dump_to_file(&path)
            {
                eprintln!("Failed to dump lumina trace to {path}: {err}");
            }
            // Tear down every remaining window session (including the primary
            // window, whose ambient backs the thread-local `DEFAULT_AMBIENT`)
            // while thread-local storage is still alive. Otherwise live
            // component `Owner`s / `Effect`s and `Computed` memos would drop
            // during main-thread TLS destruction after reactive TLS keys have
            // already been torn down.
            runner.teardown_all();
            run_result?;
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

    /// Runs the application headlessly on a deterministic virtual clock
    /// without creating an OS window or event loop.
    ///
    /// Executes any configured `after` delay and scripted actions (`--script`),
    /// optionally writing `--video` frames, `--tree` JSON, `--trace` JSONL, and
    /// a final `--snap` PNG when `config.path` is set.
    #[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
    pub fn run_headless(self, config: SnapConfig) -> Result<(), AppRunError> {
        headless::run_headless(self, config)
    }

    /// Renders the application directly to a PNG file without creating an OS
    /// window or event loop.
    ///
    /// Runs `on_setup`, builds the UI, executes the same frame pipeline as
    /// [`run`](Self::run) on a deterministic virtual clock for `config.after`
    /// and any scripted actions, renders via
    /// [`HeadlessContext`](lumina::HeadlessContext), and writes the PNG
    /// atomically to `config.path`.
    #[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
    pub fn render_to_png(self, config: SnapConfig) -> Result<(), AppRunError> {
        headless::render_to_png(self, config)
    }

    /// Renders the application headlessly and returns the encoded PNG bytes in
    /// memory without touching the filesystem or creating a window.
    #[cfg(all(feature = "headless", not(target_arch = "wasm32")))]
    pub fn render_to_png_bytes(self, config: SnapConfig) -> Result<Vec<u8>, AppRunError> {
        headless::render_to_png_bytes(self, config)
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

/// Per-window runtime state owned by [`RunnerState`].
struct WindowSession {
    title: String,
    #[cfg_attr(target_os = "ios", allow(dead_code))]
    width: u32,
    #[cfg_attr(target_os = "ios", allow(dead_code))]
    height: u32,
    min_width: Option<u32>,
    min_height: Option<u32>,
    max_width: Option<u32>,
    max_height: Option<u32>,
    position: Option<(i32, i32)>,
    maximized: bool,
    resizable: Option<bool>,
    decorations: bool,
    transparent: bool,
    macos_chrome: Option<lumina::MacosWindowChrome>,
    window_attributes_fns: Vec<windows::WindowAttributesFn>,
    background: Option<BackgroundSource>,
    setup_fn: Option<Box<dyn FnOnce(&mut SetupContext)>>,
    build_fn: Rc<RefCell<windows::BuildFn>>,
    command_fn: Option<Box<dyn FnMut(lumina::StandardCommand) -> bool>>,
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
    renderer_config: lumina::RendererConfig,
    scroll_signal: Option<Signal<crate::ScrollState>>,
    direction: Option<lumina::Direction>,
    continuous_redraw: bool,
    foreign_textures: ForeignTextureUpdater,
    ambient: Rc<crate::window_scope::WindowAmbient>,

    pacer: FramePacer,
    last_timer_tick: Option<Instant>,
    animations_active: bool,
    has_continuous_animations: bool,
    ime_active: bool,
    reveal_insets: lumina::api::SafeAreaInsets,
    reveal_focused: Option<String>,
    last_blink_phase: bool,
    pending_resize: Option<(u32, u32)>,
    rendering: bool,
    is_focused: bool,

    window: Option<Arc<Window>>,
    active_window: Rc<RefCell<Option<Arc<Window>>>>,
    renderer: Option<Renderer<'static>>,
    engine: Engine,
    view_tree: Option<ViewTree>,
    shared_on_complete: Option<crate::shared_transition::OnComplete>,
    pending_view: Rc<RefCell<Option<View>>>,
    needs_rebuild: Rc<Cell<bool>>,
    wake_requested: Rc<Cell<bool>>,
    _build_effect: Option<Effect>,
}

impl WindowSession {
    #[cfg(not(target_arch = "wasm32"))]
    fn from_spec(spec: WindowSpec, build: windows::BuildFn, now: Instant) -> Self {
        let ambient = Rc::new(crate::window_scope::WindowAmbient::new());
        let scroll_signal = {
            let _guard = crate::window_scope::enter_ambient(&ambient);
            register_root_scroller(spec.scrollable)
        };
        Self {
            title: spec.title,
            width: spec.width,
            height: spec.height,
            min_width: spec.min_width,
            min_height: spec.min_height,
            max_width: spec.max_width,
            max_height: spec.max_height,
            position: spec.position,
            maximized: spec.maximized,
            resizable: spec.resizable,
            decorations: spec.decorations,
            transparent: spec.transparent,
            macos_chrome: spec.macos_chrome,
            window_attributes_fns: spec.window_attributes_fns,
            background: spec.background,
            setup_fn: spec.setup_fn,
            build_fn: Rc::new(RefCell::new(build)),
            command_fn: spec.command_fn,
            close_fn: spec.close_fn,
            file_drop_fn: spec.file_drop_fn,
            event_fn: spec.event_fn,
            key_event_fns: spec.key_event_fns,
            modifiers: winit::keyboard::ModifiersState::empty(),
            tick_fns: spec.tick_fns,
            after_tick_fns: spec.after_tick_fns,
            after_build_fns: spec.after_build_fns,
            after_layout_fns: spec.after_layout_fns,
            frame_fns: spec.frame_fns,
            renderer_config: spec.renderer_config,
            scroll_signal,
            direction: spec.direction,
            continuous_redraw: spec.continuous_redraw,
            foreign_textures: ForeignTextureUpdater::default(),
            ambient,
            pacer: FramePacer::new(now),
            last_timer_tick: None,
            animations_active: false,
            has_continuous_animations: false,
            ime_active: false,
            reveal_insets: lumina::api::SafeAreaInsets::ZERO,
            reveal_focused: None,
            last_blink_phase: false,
            pending_resize: None,
            rendering: false,
            is_focused: false,
            window: None,
            active_window: Rc::new(RefCell::new(None)),
            renderer: None,
            engine: Engine::new(240),
            view_tree: None,
            shared_on_complete: None,
            pending_view: Rc::new(RefCell::new(None)),
            needs_rebuild: Rc::new(Cell::new(false)),
            wake_requested: Rc::new(Cell::new(false)),
            _build_effect: None,
        }
    }

    fn set_active_window(&mut self, window: Option<Arc<Window>>) {
        *self.active_window.borrow_mut() = window.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            *self.ambient.active_window.borrow_mut() = window.as_ref().map(Arc::downgrade);
        }
        self.window = window;
    }

    fn window_attributes(&self) -> winit::window::WindowAttributes {
        let attrs = Window::default_attributes()
            .with_title(&self.title)
            .with_maximized(self.maximized)
            .with_resizable(self.resizable.unwrap_or(true))
            .with_decorations(self.decorations)
            .with_transparent(self.transparent);
        // On iOS, let UIKit / the active `UIWindowScene` own the window bounds
        // rather than clamping the root `UIWindow` to desktop's 800×600 default.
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
        let attrs = apply_macos_chrome_window_attributes(attrs, self.macos_chrome.as_ref());
        self.window_attributes_fns
            .iter()
            .fold(attrs, |acc, configure| configure(acc))
    }

    fn apply_pending_view(&mut self) {
        let _ambient = crate::window_scope::enter_ambient(&self.ambient);
        install_pending_view(
            &self.pending_view,
            &mut self.view_tree,
            &mut self.shared_on_complete,
            &mut self.after_build_fns,
            self.renderer.as_mut().map(|r| r.interaction_state_mut()),
        );
    }

    fn cursor_blink_next_wake(&self, start_time: Instant, now: Instant) -> Option<Instant> {
        if !self.ime_active {
            return None;
        }
        let elapsed_ms = start_time.elapsed().as_millis() as u64;
        let phase = (elapsed_ms / 500).is_multiple_of(2);
        if phase != self.last_blink_phase {
            return Some(now);
        }
        let next_phase_ms = ((elapsed_ms / 500) + 1) * 500;
        let wait_ms = next_phase_ms.saturating_sub(elapsed_ms);
        Some(now + Duration::from_millis(wait_ms))
    }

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

    fn widget_timer_next_wake(&self, now: Instant) -> Option<Instant> {
        self.renderer
            .as_ref()?
            .interaction_state()
            .next_timer_deadline()
            .map(|remaining| now + remaining)
    }

    fn animated_texture_next_wake(&self, now: Instant) -> Option<Instant> {
        self.renderer
            .as_ref()?
            .next_animated_texture_wake()
            .map(|remaining| now + remaining)
    }

    fn next_external_deadline(
        &self,
        start_time: Instant,
        now: Instant,
        interval_wake: Option<Instant>,
        profiler_wake: Option<Instant>,
    ) -> Option<Instant> {
        let deadlines = [
            self.cursor_blink_next_wake(start_time, now),
            self.tooltip_next_wake(),
            self.widget_timer_next_wake(now),
            self.animated_texture_next_wake(now),
            interval_wake,
            profiler_wake,
        ];
        earliest_wake(&deadlines)
    }

    /// Drops this window's build Effect, ambient component/scroll/cache state,
    /// `ViewTree`, `Renderer`, and OS `Window` handle.
    #[cfg(not(target_arch = "wasm32"))]
    fn teardown(&mut self) {
        {
            let _ambient = crate::window_scope::enter_ambient(&self.ambient);
            self._build_effect = None;
            self.ambient.clear();
        }
        self.pending_view.borrow_mut().take();
        self.needs_rebuild.set(false);
        self.wake_requested.set(false);
        self.view_tree = None;
        self.renderer = None;
        self.set_active_window(None);
    }
}

struct RunnerState {
    #[cfg_attr(
        any(
            target_arch = "wasm32",
            not(any(target_os = "macos", feature = "trace-capture"))
        ),
        allow(dead_code)
    )]
    app_title: String,
    sessions: HashMap<WindowId, WindowSession>,
    winit_to_id: HashMap<winit::window::WindowId, WindowId>,
    window_order: Vec<WindowId>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    initial_windows: Vec<(WindowSpec, windows::BuildFn)>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    close_policy: ClosePolicy,
    window_manager: WindowManager,
    focused_window: WindowId,
    devtools_target: WindowId,
    started: bool,

    #[cfg(feature = "overlays")]
    menu_bar_fn:
        Option<Rc<RefCell<Box<dyn FnMut(&AppContext) -> Vec<crate::widgets::MenuBarItem>>>>>,
    #[cfg(feature = "overlays")]
    menu_bar_style: MenuBarStyle,
    #[cfg(feature = "overlays")]
    drawn_menu_items: Rc<RefCell<Vec<crate::widgets::MenuBarItem>>>,
    #[cfg(feature = "overlays")]
    drawn_menu_revision: Signal<u64>,
    #[cfg(feature = "overlays")]
    menu_shortcuts: Rc<RefCell<Vec<menu_bar::MenuShortcutEntry>>>,
    #[cfg(feature = "overlays")]
    warned_menu_collisions: Rc<RefCell<std::collections::HashSet<(Shortcut, String, String)>>>,
    #[cfg(feature = "overlays")]
    _menu_bar_effect: Option<Effect>,
    command_fn: Option<Box<dyn FnMut(lumina::StandardCommand) -> bool>>,
    shortcuts: Vec<ShortcutEntry>,
    actions: ActionRegistry,
    shortcut_interceptors: Vec<Box<dyn FnMut(Key, Modifiers) -> bool>>,
    shortcut_registry: Rc<ShortcutRegistry<String>>,
    /// Recurring callbacks scheduled via [`AppBuilder::on_interval`].
    intervals: Vec<IntervalCallback>,
    start_time: Instant,

    #[cfg(not(target_arch = "wasm32"))]
    startup_error: Option<AppRunError>,
    #[cfg(not(target_arch = "wasm32"))]
    main_thread_sender: MainThreadSender,
    #[cfg(not(target_arch = "wasm32"))]
    main_thread_rx: std::sync::mpsc::Receiver<Box<dyn FnOnce() + Send>>,

    #[cfg(all(
        feature = "devtools",
        not(any(target_os = "android", target_os = "ios"))
    ))]
    devtools: Option<DevToolsHandle>,
    #[cfg(all(
        feature = "devtools",
        not(any(target_os = "android", target_os = "ios"))
    ))]
    devtools_port: Option<u16>,
    #[cfg(all(feature = "devtools", target_arch = "wasm32"))]
    devtools_url: Option<String>,
    /// Set from the DevTools WebSocket thread when an inbound command or
    /// disconnect needs the main thread to drain `SelectWindow` and redraw
    /// `self.devtools_target`. Paired with `EventLoopProxy::send_event(())` so
    /// the WS thread never calls `Window::request_redraw()` (`dispatch_sync` on
    /// macOS) or acquires a main-thread-contended window mutex.
    #[cfg(all(
        feature = "devtools",
        not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
    ))]
    devtools_wake_pending: Arc<std::sync::atomic::AtomicBool>,
    #[cfg(all(
        feature = "devtools",
        not(any(target_os = "android", target_os = "ios"))
    ))]
    pending_frame_capture: Arc<std::sync::Mutex<Option<lumina::FrameCapture>>>,
    #[cfg(all(
        feature = "devtools",
        not(any(target_os = "android", target_os = "ios"))
    ))]
    devtools_highlight: devtools_highlight::DevToolsHighlightState,
    #[cfg(all(feature = "devtools", feature = "inspector"))]
    last_broadcast_selection: Option<u64>,
    #[cfg(any(feature = "inspector", feature = "devtools"))]
    inspector_consumed_press: bool,
    #[cfg(feature = "inspector")]
    inspector: lumina::Inspector,
    #[cfg(feature = "inspector")]
    inspector_panel: crate::tools::InspectorPanel,
    #[cfg(feature = "profiler")]
    profiler_panel: crate::tools::ProfilerPanel,
    #[cfg(all(feature = "profiler", not(target_arch = "wasm32")))]
    profiler_target_fps_override: bool,
    #[cfg(feature = "trace-capture")]
    trace_recorder: Option<lumina_devtools::trace::TraceRecorderHandle>,
    #[cfg(feature = "trace-capture")]
    #[cfg_attr(
        not(all(
            feature = "devtools",
            not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
        )),
        allow(dead_code)
    )]
    trace_ring_config: lumina_devtools::trace::TraceRingConfig,
    #[cfg(feature = "trace-capture")]
    trace_hotkey_enabled: bool,
    #[cfg(feature = "trace-viewer")]
    trace_scope_panel: crate::tools::TraceScopePanel,

    #[cfg(target_os = "macos")]
    macos_app_menu: Rc<RefCell<Option<macos_menu::MacOsAppMenu>>>,

    #[cfg(target_arch = "wasm32")]
    web_pending_init: Rc<RefCell<Option<Renderer<'static>>>>,
    #[cfg(target_arch = "wasm32")]
    _before_unload_guard: Option<BeforeUnloadGuard>,
    #[cfg(target_arch = "wasm32")]
    browser_back_enabled: bool,
    #[cfg(target_arch = "wasm32")]
    web_browser_back: Option<WebBrowserBack>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for RunnerState {
    fn drop(&mut self) {
        self.teardown_all();
    }
}

impl RunnerState {
    /// Tears down all remaining window sessions and runner-owned reactive
    /// handles before `AppBuilder::run` returns (and idempotently on `Drop`).
    ///
    /// Closing via app quit (`⌘Q`) or `ClosePolicy::ExitOnPrimaryClose` leaves
    /// `WindowId::PRIMARY` intact until the event loop exits (so platforms that
    /// background rather than exit keep their surface alive). Draining every
    /// remaining session here ensures `WindowSession::teardown()` clears
    /// `DEFAULT_AMBIENT` while main-thread TLS is still intact.
    #[cfg(not(target_arch = "wasm32"))]
    fn teardown_all(&mut self) {
        #[cfg(feature = "overlays")]
        {
            self._menu_bar_effect = None;
        }
        #[cfg(target_os = "macos")]
        {
            *self.macos_app_menu.borrow_mut() = None;
        }
        for (_, mut session) in self.sessions.drain() {
            session.teardown();
        }
        self.winit_to_id.clear();
        self.window_order.clear();
        let _ = SIGNAL_SLOTS.try_with(|slots| slots.borrow_mut().clear());
    }

    /// Publishes the current open-window inventory to `DevToolsServer` /
    /// `WasmDevToolsClient` so `ListWindows` answers with fresh metadata.
    fn sync_devtools_windows(&self) {
        #[cfg(all(
            feature = "devtools",
            not(any(target_os = "android", target_os = "ios"))
        ))]
        if let Some(dt) = &self.devtools {
            let summaries: Vec<lumina_devtools::WindowSummary> = self
                .window_order
                .iter()
                .filter_map(|id| {
                    let session = self.sessions.get(id)?;
                    let (width, height) = session
                        .renderer
                        .as_ref()
                        .map(Renderer::physical_size)
                        .unwrap_or((session.width, session.height));
                    let scale_factor = session
                        .renderer
                        .as_ref()
                        .map(|r| f64::from(r.scale_factor()))
                        .unwrap_or(1.0);
                    Some(lumina_devtools::WindowSummary::new(
                        id.to_string(),
                        session.title.clone(),
                        width,
                        height,
                        scale_factor,
                        id.is_primary(),
                        session.is_focused,
                    ))
                })
                .collect();
            dt.set_windows(summaries, Some(self.devtools_target.to_string()));
        }
    }

    /// Processes any queued `SelectWindow` requests from remote devtools / MCP
    /// clients, retargeting inspection, synthetic input, and swapchain
    /// screenshots to the requested window.
    fn drain_devtools_window_select(&mut self) {
        #[cfg(all(
            feature = "devtools",
            not(any(target_os = "android", target_os = "ios"))
        ))]
        loop {
            let next_target = self
                .devtools
                .as_ref()
                .and_then(|dt| dt.take_pending_window_select());
            let Some(target_str) = next_target else {
                break;
            };
            let parsed = parse_devtools_window_id(&target_str);
            let old_target = self.devtools_target;
            if let Some(id) = parsed
                && self.sessions.contains_key(&id)
            {
                if old_target != id
                    && let Some(tree) = self
                        .sessions
                        .get_mut(&old_target)
                        .and_then(|s| s.view_tree.as_mut())
                {
                    if self.devtools_highlight.has_active_target() {
                        self.devtools_highlight.clear_all(tree);
                    }
                    if let Some(old_session) = self.sessions.get_mut(&old_target) {
                        old_session.pacer.activity().request_frame();
                    }
                }
                self.select_devtools_target(id);
                if let Some(session) = self.sessions.get_mut(&id) {
                    session.pacer.activity().request_frame();
                    if let Some(window) = &session.window {
                        window.request_redraw();
                    }
                }
                if let Some(dt) = &self.devtools {
                    dt.send_window_selected(target_str);
                }
                self.sync_devtools_windows();
            } else if let Some(dt) = &self.devtools {
                dt.send_window_select_failed(target_str, "window is not open");
            }
        }
    }

    /// Snapshot summaries of all currently open windows, ready for future
    /// `lumina-devtools` multi-window inspection (`ListWindows` / `SelectWindow`).
    #[allow(dead_code)]
    pub(crate) fn window_summaries(&self) -> Vec<windows::WindowSummary> {
        self.window_order
            .iter()
            .filter_map(|id| {
                let session = self.sessions.get(id)?;
                let (width, height) = session
                    .renderer
                    .as_ref()
                    .map(Renderer::size)
                    .unwrap_or((session.width as f32, session.height as f32));
                Some(windows::WindowSummary {
                    id: *id,
                    title: session.title.clone(),
                    width,
                    height,
                    focused: session.is_focused,
                    is_primary: id.is_primary(),
                })
            })
            .collect()
    }

    /// Retargets devtools inspection/capture to another open window.
    #[allow(dead_code)]
    pub(crate) fn select_devtools_target(&mut self, id: WindowId) -> bool {
        if !self.sessions.contains_key(&id) {
            return false;
        }
        self.devtools_target = id;
        self.sync_devtools_windows();
        true
    }

    /// Creates the reactive menu bar Effect when `.menu_bar(...)` was configured.
    #[cfg(feature = "overlays")]
    fn create_menu_bar_effect(&mut self) {
        self._menu_bar_effect = None;
        let Some(menu_bar_fn) = self.menu_bar_fn.clone() else {
            return;
        };

        let primary_active_window = self
            .sessions
            .get(&WindowId::PRIMARY)
            .map(|s| Rc::clone(&s.active_window))
            .unwrap_or_else(|| Rc::new(RefCell::new(None)));
        let primary_foreign_textures = self
            .sessions
            .get(&WindowId::PRIMARY)
            .map(|s| s.foreign_textures.clone())
            .unwrap_or_default();
        let window_manager = self.window_manager.clone();
        let start_time = self.start_time;
        let shortcut_registry = self.shortcut_registry.clone();
        let actions = self.actions.clone();
        #[cfg(not(target_arch = "wasm32"))]
        let main_thread_sender = self.main_thread_sender.clone();
        #[cfg(feature = "trace-capture")]
        let trace_recorder = self.trace_recorder.clone();
        let drawn_menu_items = self.drawn_menu_items.clone();
        let drawn_menu_revision = self.drawn_menu_revision.clone();
        let menu_shortcuts = self.menu_shortcuts.clone();
        let warned_collisions = self.warned_menu_collisions.clone();
        let style = self.menu_bar_style;
        let app_shortcut_meta: Rc<Vec<(Option<ActionId>, Shortcut, String)>> = Rc::new(
            self.shortcuts
                .iter()
                .map(|s| (s.action_id, s.shortcut.clone(), s.name.clone()))
                .collect(),
        );
        #[cfg(target_os = "macos")]
        let macos_app_menu = self.macos_app_menu.clone();

        self._menu_bar_effect = Some(Effect::new(move || {
            let cx = AppContext {
                window_id: WindowId::PRIMARY,
                window_manager: window_manager.clone(),
                window: primary_active_window.borrow().clone(),
                clock: AppClock::Real(start_time),
                shortcut_registry: shortcut_registry.clone(),
                actions: actions.clone(),
                foreign_textures: primary_foreign_textures.clone(),
                #[cfg(not(target_arch = "wasm32"))]
                main_thread_sender: main_thread_sender.clone(),
                #[cfg(feature = "trace-capture")]
                trace_recorder: trace_recorder.clone(),
            };
            let menus = (menu_bar_fn.borrow_mut())(&cx);
            let shortcuts = menu_bar::collect_menu_shortcuts(&menus);
            menu_bar::warn_shortcut_collisions(
                &shortcuts,
                &app_shortcut_meta,
                &actions,
                &mut warned_collisions.borrow_mut(),
            );
            *menu_shortcuts.borrow_mut() = shortcuts;

            #[cfg(target_os = "macos")]
            if style.uses_native_bar()
                && let Some(ref mut mac_menu) = *macos_app_menu.borrow_mut()
                && let Err(err) = mac_menu.sync_menu_bar(&menus)
            {
                tracing::warn!("failed to sync macOS native menu bar: {err}");
            }

            if style.draws_in_window() {
                *drawn_menu_items.borrow_mut() = menus;
                drawn_menu_revision.update(|rev| *rev = rev.wrapping_add(1));
            }
        }));
    }

    /// Creates (or recreates) the reactive build Effect for the window `id`.
    fn create_build_effect_for(&mut self, id: WindowId) {
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        session._build_effect = None;

        let build_fn = session.build_fn.clone();
        let pending_view = session.pending_view.clone();
        let needs_rebuild = session.needs_rebuild.clone();
        let wake_requested = session.wake_requested.clone();
        let active_window = session.active_window.clone();
        let ambient = Rc::clone(&session.ambient);

        let redraw_waker: Rc<dyn Fn()> = Rc::new({
            let active_window = active_window.clone();
            let wake_requested = wake_requested.clone();
            move || {
                wake_requested.set(true);
                if let Some(window) = active_window.borrow().as_ref() {
                    window.request_redraw();
                }
            }
        });
        {
            let _guard = crate::window_scope::enter_ambient(&ambient);
            crate::component::set_redraw_requester(Rc::clone(&redraw_waker));
        }
        session.foreign_textures.set_wake(Rc::clone(&redraw_waker));

        let start_time = self.start_time;
        let window_manager = self.window_manager.clone();
        let shortcut_registry = self.shortcut_registry.clone();
        let actions = self.actions.clone();
        let foreign_textures = session.foreign_textures.clone();
        #[cfg(not(target_arch = "wasm32"))]
        let main_thread_sender = self.main_thread_sender.clone();
        #[cfg(feature = "trace-capture")]
        let trace_recorder = self.trace_recorder.clone();
        let scroll_signal = session.scroll_signal.clone();
        let direction = session.direction;
        #[cfg(feature = "overlays")]
        let draw_menu_bar =
            id.is_primary() && self.menu_bar_fn.is_some() && self.menu_bar_style.draws_in_window();
        #[cfg(feature = "overlays")]
        let drawn_menu_items = self.drawn_menu_items.clone();
        #[cfg(feature = "overlays")]
        let drawn_menu_revision = self.drawn_menu_revision.clone();

        let first_run = Cell::new(true);
        session._build_effect = Some(Effect::new(move || {
            let _guard = crate::window_scope::enter_ambient(&ambient);
            // Every build reads the ambient theme — tracking it here subscribes
            // the window to display preferences, `ThemeContext::set_current(...)`,
            // and `ctx.set(...)` on the ambient context.
            let _ = crate::theme::ThemeContext::current_theme();
            crate::reset_build_ids();
            let cx = AppContext {
                window_id: id,
                window_manager: window_manager.clone(),
                window: active_window.borrow().clone(),
                clock: AppClock::Real(start_time),
                shortcut_registry: shortcut_registry.clone(),
                actions: actions.clone(),
                foreign_textures: foreign_textures.clone(),
                #[cfg(not(target_arch = "wasm32"))]
                main_thread_sender: main_thread_sender.clone(),
                #[cfg(feature = "trace-capture")]
                trace_recorder: trace_recorder.clone(),
            };
            let wrap_root = |raw: View| {
                let root = crate::app_root(raw, scroll_signal.as_ref());
                #[cfg(feature = "overlays")]
                if draw_menu_bar {
                    return menu_bar::wrap_with_drawn_menu_bar(
                        root,
                        drawn_menu_items.clone(),
                        drawn_menu_revision.clone(),
                    );
                }
                root
            };
            #[cfg(feature = "i18n")]
            let effective_direction = direction.or_else(crate::i18n::active_locale_direction);
            #[cfg(not(feature = "i18n"))]
            let effective_direction = direction;
            let view = match effective_direction {
                Some(dir) => crate::with_direction(dir, || {
                    wrap_root((build_fn.borrow_mut())(&cx)).with_style(|s| {
                        if s.direction.is_none() {
                            s.direction(dir)
                        } else {
                            s
                        }
                    })
                }),
                None => wrap_root((build_fn.borrow_mut())(&cx)),
            };
            *pending_view.borrow_mut() = Some(view);
            needs_rebuild.set(true);
            if first_run.get() {
                first_run.set(false);
            } else {
                redraw_waker();
            }
        }));
    }

    /// Dispatches window + app key callbacks, devtools/inspector/profiler
    /// toggles, shortcuts, and system-back for `win_id`.
    fn dispatch_app_key(
        &mut self,
        win_id: WindowId,
        key: Key,
        pressed: bool,
        mods: Modifiers,
        tree_consumed: bool,
    ) {
        let Some(session) = self.sessions.get_mut(&win_id) else {
            return;
        };

        let is_devtools_target = win_id == self.devtools_target;

        if pressed && is_devtools_target {
            #[cfg(feature = "inspector")]
            if key == Key::F12 {
                for f in &mut session.key_event_fns {
                    f(key, pressed, mods);
                }
                self.inspector_panel.toggle();
                return;
            }
            #[cfg(all(feature = "devtools", not(feature = "inspector")))]
            if key == Key::F12
                && self
                    .devtools
                    .as_ref()
                    .is_some_and(|dt| dt.connected_clients() > 0)
            {
                for f in &mut session.key_event_fns {
                    f(key, pressed, mods);
                }
                self.devtools_highlight.toggle_picking();
                session.pacer.activity().request_frame();
                return;
            }
            #[cfg(feature = "profiler")]
            if key == Key::F9 {
                for f in &mut session.key_event_fns {
                    f(key, pressed, mods);
                }
                self.profiler_panel.toggle();
                return;
            }
            #[cfg(feature = "trace-viewer")]
            if self.trace_hotkey_enabled
                && self.actions.matches_action(
                    ACTION_TRACE_SCOPE,
                    key,
                    mods.ctrl,
                    mods.shift,
                    mods.alt,
                    mods.meta,
                )
            {
                for f in &mut session.key_event_fns {
                    f(key, pressed, mods);
                }
                if let Some(ref recorder) = self.trace_recorder {
                    self.trace_scope_panel.toggle_frozen(recorder);
                    session.pacer.activity().request_frame();
                }
                return;
            }
            #[cfg(feature = "trace-viewer")]
            if key == Key::Escape && self.trace_scope_panel.is_visible() {
                self.trace_scope_panel.close();
                session.pacer.activity().request_frame();
                return;
            }
            #[cfg(all(
                feature = "trace-capture",
                not(feature = "trace-viewer"),
                not(target_arch = "wasm32")
            ))]
            if self.trace_hotkey_enabled
                && self.actions.matches_action(
                    ACTION_TRACE_SCOPE,
                    key,
                    mods.ctrl,
                    mods.shift,
                    mods.alt,
                    mods.meta,
                )
            {
                for f in &mut session.key_event_fns {
                    f(key, pressed, mods);
                }
                if let Some(ref recorder) = self.trace_recorder {
                    let path = std::env::var("LUMINA_TRACE_OUT").unwrap_or_else(|_| {
                        let ts = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        format!("lumina-trace-{ts}.lumina-trace")
                    });
                    match recorder.dump_to_file(&path) {
                        Ok(n) => eprintln!("Lumina trace dumped to {path} ({n} bytes)"),
                        Err(err) => eprintln!("Failed to dump lumina trace to {path}: {err}"),
                    }
                }
                return;
            }
        }
        #[cfg(feature = "overlays")]
        let menu_shortcuts = self.menu_shortcuts.borrow().clone();
        dispatch_app_key_core(
            &mut session.key_event_fns,
            &mut self.shortcut_interceptors,
            &mut self.shortcuts,
            &self.actions,
            #[cfg(feature = "overlays")]
            &menu_shortcuts,
            session.view_tree.as_mut(),
            session.renderer.as_ref().map(|r| r.interaction_state()),
            key,
            pressed,
            mods,
            tree_consumed,
        );
        self.drain_pending_commands_for(win_id);
    }

    fn drain_pending_commands_for(&mut self, win_id: WindowId) -> bool {
        let Some(session) = self.sessions.get_mut(&win_id) else {
            return false;
        };
        let _ambient = crate::window_scope::enter_ambient(&session.ambient);
        let ran_cmds = drain_commands_with_fallback(
            session.view_tree.as_mut(),
            session.renderer.as_mut().map(|r| r.interaction_state_mut()),
            session.command_fn.as_mut(),
            self.command_fn.as_mut(),
        );
        let ran_actions = dispatch_registered_actions(&mut self.shortcuts);
        let ran = ran_cmds || ran_actions;
        if ran {
            session.pacer.activity().request_frame();
        }
        ran
    }
}

pub(crate) fn dispatch_registered_actions(shortcuts: &mut [ShortcutEntry]) -> bool {
    let actions = crate::drain_pending_actions();
    if actions.is_empty() {
        return false;
    }
    let mut ran_any = false;
    lumina::batch(|| {
        for id in actions {
            if let Some(entry) = shortcuts.iter_mut().find(|e| e.action_id == Some(id)) {
                (entry.handler)();
                ran_any = true;
            }
        }
    });
    ran_any
}

fn drain_commands_with_fallback(
    mut view_tree: Option<&mut ViewTree>,
    mut interaction_state: Option<&mut lumina::InteractionContext>,
    mut window_command_fn: Option<&mut Box<dyn FnMut(lumina::StandardCommand) -> bool>>,
    mut app_command_fn: Option<&mut Box<dyn FnMut(lumina::StandardCommand) -> bool>>,
) -> bool {
    let cmds = crate::drain_pending_commands();
    if cmds.is_empty() {
        return false;
    }
    for cmd in cmds {
        let mut consumed = match (view_tree.as_deref_mut(), interaction_state.as_deref_mut()) {
            (Some(tree), Some(state)) => tree.handle_command(state, cmd),
            _ => false,
        };
        if !consumed && let Some(handler) = window_command_fn.as_deref_mut() {
            consumed = handler(cmd);
        }
        if !consumed && let Some(handler) = app_command_fn.as_deref_mut() {
            let _ = handler(cmd);
        }
    }
    true
}

/// Classifies whether a winit key event is a discrete system-back press.
///
/// Android delivers `Keycode::Back` (both hardware/3-button Back and the
/// edge-swipe Back gesture) as `logical_key = NamedKey::BrowserBack` paired
/// with `physical_key = PhysicalKey::Unidentified(NativeKeyCode::Android(4))`.
/// Desktop and web keyboards with dedicated Back keys emit `BrowserBack` or
/// `GoBack`. Repeat events and key releases are ignored so a held key fires
/// back once.
fn is_system_back_key(
    logical_key: &winit::keyboard::Key,
    physical_key: winit::keyboard::PhysicalKey,
    state: ElementState,
    repeat: bool,
) -> bool {
    use winit::keyboard::{Key as WinitKey, KeyCode, NamedKey, PhysicalKey};
    if state != ElementState::Pressed || repeat {
        return false;
    }
    matches!(
        logical_key,
        WinitKey::Named(NamedKey::BrowserBack | NamedKey::GoBack)
    ) || matches!(physical_key, PhysicalKey::Code(KeyCode::BrowserBack))
}

/// Closes or backgrounds the app when a close/root-back request is permitted
/// by `on_close`.
///
/// On Android, exiting the winit event loop finishes `NativeActivity` while
/// Android keeps the Linux process warm, which trips winit's one-shot
/// `EVENT_LOOP_CREATED` guard if the user relaunches the app. Moving the task
/// to the background (`Activity.moveTaskToBack(true)`) matches Android 12+'s
/// root-back convention and keeps `suspended()` / `resumed()` working cleanly.
#[cfg(not(target_arch = "wasm32"))]
fn exit_or_background_app(
    event_loop: &ActiveEventLoop,
    #[cfg_attr(not(target_os = "android"), allow(unused_variables))] renderer: Option<&Renderer>,
) {
    #[cfg(target_os = "android")]
    {
        if renderer.is_some_and(Renderer::move_android_task_to_back) {
            return;
        }
    }
    event_loop.exit();
}

/// Drains any [`StandardCommand`](lumina::StandardCommand) values enqueued via
/// [`crate::dispatch_command`], offering each to the focused view tree first
/// and then to the application's `on_command` fallback.
///
/// Returns `true` if at least one command was drained.
#[cfg(any(feature = "headless", feature = "test-harness"))]
pub(crate) fn drain_commands(
    mut view_tree: Option<&mut ViewTree>,
    mut interaction_state: Option<&mut lumina::InteractionContext>,
    mut command_fn: Option<&mut Box<dyn FnMut(lumina::StandardCommand) -> bool>>,
) -> bool {
    let cmds = crate::drain_pending_commands();
    if cmds.is_empty() {
        return false;
    }
    for cmd in cmds {
        let consumed = match (view_tree.as_deref_mut(), interaction_state.as_deref_mut()) {
            (Some(tree), Some(state)) => tree.handle_command(state, cmd),
            _ => false,
        };
        if !consumed && let Some(handler) = command_fn.as_deref_mut() {
            let _ = handler(cmd);
        }
    }
    true
}

fn is_command_key_chord(key: Key, ctrl: bool, cmd: bool) -> bool {
    ctrl || cmd
        || matches!(
            key,
            Key::F1
                | Key::F2
                | Key::F3
                | Key::F4
                | Key::F5
                | Key::F6
                | Key::F7
                | Key::F8
                | Key::F9
                | Key::F10
                | Key::F11
                | Key::F12
        )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_app_key_core(
    key_event_fns: &mut [Box<dyn FnMut(Key, bool, Modifiers)>],
    shortcut_interceptors: &mut [Box<dyn FnMut(Key, Modifiers) -> bool>],
    shortcuts: &mut [ShortcutEntry],
    actions: &ActionRegistry,
    #[cfg(feature = "overlays")] menu_shortcuts: &[menu_bar::MenuShortcutEntry],
    view_tree: Option<&mut ViewTree>,
    interaction_state: Option<&lumina::InteractionContext>,
    key: Key,
    pressed: bool,
    mods: Modifiers,
    tree_consumed: bool,
) {
    for f in key_event_fns {
        f(key, pressed, mods);
    }

    if !pressed {
        return;
    }

    // Escape consumed by the tree (e.g. closing an overlay or cancelling a drag)
    // must not also fire app-level Escape shortcuts or system back.
    if key == Key::Escape && tree_consumed {
        return;
    }

    let ctrl = mods.ctrl;
    let shift = mods.shift;
    let alt = mods.alt;
    let cmd = mods.meta;

    #[cfg(feature = "toast")]
    if crate::widgets::toast_host::handle_focus_shortcut(key, ctrl, shift, alt, cmd) {
        return;
    }

    let ime_focused = match (interaction_state, view_tree.as_deref()) {
        (Some(state), Some(tree)) => tree.focused_view_wants_ime(state),
        _ => false,
    };

    #[cfg(feature = "overlays")]
    if matches!(
        menu_bar::dispatch_menu_shortcut(
            menu_shortcuts,
            key,
            ctrl,
            shift,
            alt,
            cmd,
            tree_consumed,
            ime_focused,
        ),
        menu_bar::MenuKeyOutcome::Claimed
    ) {
        return;
    }

    for entry in shortcuts.iter_mut() {
        let matched = if let Some(id) = entry.action_id {
            entry.global && actions.matches_action(id, key, ctrl, shift, alt, cmd)
        } else {
            entry.global && entry.shortcut.matches(key, ctrl, shift, alt, cmd)
        };
        if matched {
            (entry.handler)();
            return;
        }
    }

    if tree_consumed {
        return;
    }

    if ime_focused && !is_command_key_chord(key, ctrl, cmd) {
        return;
    }

    for interceptor in shortcut_interceptors.iter_mut() {
        if interceptor(key, mods) {
            return;
        }
    }

    for entry in shortcuts.iter_mut() {
        let matched = if let Some(id) = entry.action_id {
            !entry.global && actions.matches_action(id, key, ctrl, shift, alt, cmd)
        } else {
            !entry.global && entry.shortcut.matches(key, ctrl, shift, alt, cmd)
        };
        if matched {
            (entry.handler)();
            return;
        }
    }

    if key == Key::Escape
        && let Some(tree) = view_tree
    {
        crate::back::dispatch_back(tree);
    }
}

pub(crate) fn build_shortcut_registry(shortcuts: &[ShortcutEntry]) -> Rc<ShortcutRegistry<String>> {
    let mut reg = ShortcutRegistry::new();
    for entry in shortcuts {
        reg.register(entry.shortcut.clone(), entry.name.clone());
    }
    Rc::new(reg)
}

pub(crate) fn register_root_scroller(scrollable: bool) -> Option<Signal<crate::ScrollState>> {
    if !scrollable {
        return None;
    }
    let signal = Signal::new(crate::ScrollState::new());
    let controller =
        crate::ScrollController::from_signals(&signal, None, None, crate::ScrollAxis::Vertical);
    crate::register_scroll_container(
        crate::ScrollContainer::new("app-scroll-viewport", &controller)
            .content_key("app-scroll-viewport"),
    );
    Some(signal)
}

pub(crate) fn install_pending_view(
    pending_view: &Rc<RefCell<Option<View>>>,
    view_tree: &mut Option<ViewTree>,
    shared_on_complete: &mut Option<crate::shared_transition::OnComplete>,
    after_build_fns: &mut [Box<dyn FnMut(&mut ViewTree)>],
    interaction_state: Option<&mut lumina::InteractionContext>,
) {
    let Some(view) = pending_view.borrow_mut().take() else {
        return;
    };

    // Presence exits snap (no ghost) under Reduce, and that capture happens
    // inside `set_root` before layout hands the tree its preference.
    let motion = crate::preferences::preferences_untracked().motion;

    if let Some(tree) = view_tree.as_mut() {
        tree.set_motion_preference(motion);
        // Arm any pending shared-element transition before the root swap —
        // the engine captures old-side snapshots during set_root itself.
        crate::shared_transition::arm_pending(tree, shared_on_complete);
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
                *view_tree = Some(tree);
            }
            Err(e) => eprintln!("Failed to create ViewTree: {e}"),
        }
    }

    if let Some(tree) = view_tree.as_ref() {
        crate::component::sync_components(tree);
    }

    if let Some(tree) = view_tree.as_mut() {
        for f in after_build_fns {
            f(tree);
        }
    }

    if let Some(state) = interaction_state {
        crate::run_post_build(state);
    }
}

pub(crate) fn step_fixed_tick(
    dt: f32,
    interaction_state: &mut lumina::InteractionContext,
    tree: &mut ViewTree,
    tick_fns: &mut [Box<dyn FnMut(f32)>],
) -> bool {
    crate::sync_focus_visibility(interaction_state);
    let mut active = interaction_state.update_animations(dt);
    active |= tree.update_overlay_animations(dt);
    active |= tree.update_screen_transition(dt);
    active |= tree.update_shared_transition(dt);
    // Registered scroll containers integrate first, so an app's own tick sees
    // this tick's positions.
    crate::scroll_registry::drive_physics(dt);
    for f in tick_fns {
        f(dt);
    }
    active
}

pub(crate) fn run_post_tick(
    tree: &mut ViewTree,
    after_tick_fns: &mut [Box<dyn FnMut(&mut ViewTree)>],
    frame_fns: &mut [Box<dyn FnMut(&ViewTree)>],
) {
    crate::component::process_partial_updates(tree, |key, err| {
        eprintln!("patch_subtree({}) failed: {}", key, err);
    });
    crate::scroll_registry::drive_offsets(tree);
    crate::scroll_registry::drive_fades(tree);
    for f in after_tick_fns {
        f(tree);
    }
    for f in frame_fns {
        f(tree);
    }
}

pub(crate) fn run_post_layout(
    tree: &mut ViewTree,
    interaction_state: &mut lumina::InteractionContext,
    frame_dt: f32,
    scale_factor: f32,
    shared_on_complete: &mut Option<crate::shared_transition::OnComplete>,
    after_layout_fns: &mut [Box<dyn FnMut(&mut ViewTree)>],
) -> bool {
    let mut active = tree.has_animating_sizes();
    active |= interaction_state.update_presence_animations(tree, frame_dt);

    if tree.has_pending_overlay_animation() {
        active = true;
    }
    if tree
        .screen_transition()
        .is_some_and(|st| !st.is_completed())
    {
        active = true;
    }
    crate::shared_transition::finish_completed(tree, shared_on_complete);
    if tree.shared_transition().is_some_and(|t| !t.is_completed()) {
        active = true;
    }

    crate::run_post_build(interaction_state);
    if let Some(st) = tree.screen_transition() {
        let ambient = tree.design_tokens().motion.transition();
        interaction_state.init_animations_from_tree(&st.outgoing, ambient);
        interaction_state.init_animations_from_tree(&st.incoming, ambient);
    }
    // `run_post_build` (e.g. toggles/checkboxes/radios newly mounted inside an
    // overlay) may flip `selected` / `focused` after `layout_frame` ran
    // `update_animations`. Keep the frame loop awake while `state_changed()` is
    // set so the follow-up tick starts and settles their spring transitions.
    active |= interaction_state.is_animating() || interaction_state.state_changed();
    crate::component::sync_overlay_components(tree);
    crate::scroll_registry::drive_bounds_and_sync(tree);
    crate::scroll_registry::drive_overlays(tree);
    interaction_state.drive_scroll_timelines(tree);

    for f in after_layout_fns {
        f(tree);
    }
    active |= crate::apply_measured_sizes_and_sync(tree);
    active |= crate::widgets::viewport::sync_viewports(tree, scale_factor);
    active
}

pub(crate) fn resolve_clear_color(
    background: Option<&BackgroundSource>,
    transparent: bool,
) -> wgpu::Color {
    match background {
        Some(BackgroundSource::Static(c)) => wgpu::Color {
            r: c.linear_r() as f64,
            g: c.linear_g() as f64,
            b: c.linear_b() as f64,
            a: if transparent { c.alpha() as f64 } else { 1.0 },
        },
        Some(BackgroundSource::Reactive(s)) => {
            let c = s.get();
            wgpu::Color {
                r: c.linear_r() as f64,
                g: c.linear_g() as f64,
                b: c.linear_b() as f64,
                a: if transparent { c.alpha() as f64 } else { 1.0 },
            }
        }
        None if transparent => wgpu::Color::TRANSPARENT,
        None => {
            let bg = ThemeContext::current_theme_untracked().colors().background;
            wgpu::Color {
                r: bg.linear_r() as f64,
                g: bg.linear_g() as f64,
                b: bg.linear_b() as f64,
                a: 1.0,
            }
        }
    }
}

impl RunnerState {
    /// Completes initialization for window `id` after its renderer is available.
    ///
    /// On desktop this runs synchronously in `resumed()` (for primary and
    /// initial secondary windows) or in `about_to_wait()` (for dynamically
    /// opened windows). On web it runs in `RedrawRequested` once async GPU
    /// initialization finishes.
    fn finish_init_session(&mut self, id: WindowId, mut renderer: Renderer<'static>) {
        let Some(ambient) = self.sessions.get(&id).map(|s| Rc::clone(&s.ambient)) else {
            return;
        };
        let _ambient_guard = crate::window_scope::enter_ambient(&ambient);

        let Some(window) = self.sessions.get(&id).and_then(|s| s.window.clone()) else {
            return;
        };

        // Before user setup, so an app can override the bundled font's
        // disambiguation defaults from `on_setup`.
        if let Err(e) = renderer.set_family_default_features(
            crate::theme::system_font_family(),
            crate::theme::system_font_features(),
        ) {
            eprintln!("Failed to set default font features: {e}");
        }

        // The renderer took its first reading of the system as it was
        // created: publish it before user setup, which may read it.
        crate::follow_renderer(&mut renderer);

        // Run user setup (icon loading, theme configuration, secondary window opens, etc.)
        let setup_fn = self.sessions.get_mut(&id).and_then(|s| s.setup_fn.take());
        let foreign_textures = self
            .sessions
            .get(&id)
            .map(|s| s.foreign_textures.clone())
            .unwrap_or_default();
        if let Some(setup) = setup_fn {
            let mut ctx = SetupContext::windowed(
                &mut renderer,
                &window,
                id,
                self.window_manager.clone(),
                foreign_textures,
                #[cfg(feature = "trace-capture")]
                self.trace_recorder.clone(),
            );
            setup(&mut ctx);
        }

        // Setup may have overridden a preference, here or on the renderer
        // it was handed; the first build sees the result.
        crate::preferences::adopt_renderer_overrides(renderer.preference_overrides());
        crate::follow_renderer(&mut renderer);

        // Set scale factor from the window (critical for HiDPI / web)
        renderer.set_scale_factor(window.scale_factor() as f32);

        // Store window reference so dispatch_event can apply cursor/IME feedback.
        // create_window_with_config does this automatically, but with_config does not.
        renderer.set_window(window.clone());

        if let Some(chrome) = self.sessions.get(&id).and_then(|s| s.macos_chrome.clone()) {
            renderer.apply_macos_chrome(chrome);
        }

        // Publish this window's real logical size to its own ambient viewport
        // signal before its first build runs.
        {
            let size = window.inner_size();
            let scale = window.scale_factor() as f32;
            crate::viewport().set(crate::layout::Viewport {
                width: size.width as f32 / scale,
                height: size.height as f32 / scale,
            });
            crate::set_safe_area_insets(renderer.safe_area_insets());
            if let Some(session) = self.sessions.get(&id) {
                crate::set_titlebar_clearance(session_titlebar_clearance(session));
            }
        }

        // Auto-detect display refresh rate for the profiler's budget line
        // unless the caller explicitly configured `profiler_target_fps`.
        #[cfg(all(feature = "profiler", not(target_arch = "wasm32")))]
        if id == self.devtools_target
            && !self.profiler_target_fps_override
            && let Some(mh) = window
                .current_monitor()
                .and_then(|mon| mon.refresh_rate_millihertz())
        {
            self.profiler_panel.set_target_fps(mh as f32 / 1000.0);
        }

        // Set up this window's ambient timer for hover delays (menus, tooltips).
        crate::set_timer(renderer.interaction_state().timer_handle());

        let title = if let Some(session) = self.sessions.get_mut(&id) {
            session.renderer = Some(renderer);
            session.title.clone()
        } else {
            return;
        };

        if id.is_primary() {
            self.start_time = Instant::now();
        }

        // Set system theme if user didn't configure one in on_setup.
        ThemeContext::ensure_current();

        // Mark open before the first build so `cx.open_window_ids()` and
        // `cx.is_window_open(id)` already see this window on frame 0.
        self.window_manager.mark_opened(id, title);

        if id.is_primary() {
            #[cfg(all(
                feature = "devtools",
                not(any(target_os = "android", target_os = "ios"))
            ))]
            {
                self.sync_devtools_windows();
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let port = devtools_highlight::resolve_devtools_port(self.devtools_port);
                    let mut dt = lumina_devtools::DevToolsServer::new(port);
                    #[cfg(feature = "trace-capture")]
                    if let Some(ref existing) = self.trace_recorder {
                        dt.set_trace_recorder(existing.clone());
                    }
                    #[cfg(feature = "trace-capture")]
                    let start_res = dt.start_with_trace_config(self.trace_ring_config.clone());
                    #[cfg(not(feature = "trace-capture"))]
                    let start_res = dt.start_with_tracing();
                    match start_res {
                        Ok(()) => {
                            let wake_pending = Arc::clone(&self.devtools_wake_pending);
                            let wake_proxy = self.main_thread_sender.proxy.clone();
                            dt.set_wake_hook(move || {
                                wake_pending.store(true, std::sync::atomic::Ordering::Release);
                                if let Some(ref proxy) = wake_proxy {
                                    let _ = proxy.send_event(());
                                }
                            });
                            let capture_slot = Arc::clone(&self.pending_frame_capture);
                            if let Some(renderer) =
                                self.sessions.get_mut(&id).and_then(|s| s.renderer.as_mut())
                            {
                                renderer.compositor_mut().on_frame_capture(move |capture| {
                                    if let Ok(mut slot) = capture_slot.lock() {
                                        *slot = Some(capture.clone());
                                    }
                                });
                            }
                            #[cfg(feature = "trace-capture")]
                            if let Some(recorder) = dt.trace_recorder() {
                                recorder.set_app_name(self.app_title.clone());
                                recorder.set_armed(true);
                                self.trace_recorder = Some(recorder);
                            }
                            self.devtools = Some(dt);
                            self.sync_devtools_windows();
                        }
                        Err(e) => eprintln!("Failed to start devtools server: {e}"),
                    }
                }
                #[cfg(target_arch = "wasm32")]
                if let Some(url) = lumina_devtools::wasm_websocket::current_browser_devtools_url(
                    self.devtools_url.as_deref(),
                    self.devtools_port,
                ) {
                    let dt = lumina_devtools::WasmDevToolsClient::new(url);
                    let wake_slot = self
                        .sessions
                        .get(&id)
                        .map(|s| Rc::clone(&s.active_window))
                        .unwrap_or_else(|| Rc::new(RefCell::new(None)));
                    dt.set_wake_hook(move || {
                        if let Some(window) = wake_slot.borrow().as_ref() {
                            window.request_redraw();
                        }
                    });
                    match dt.start() {
                        Ok(()) => {
                            let capture_slot = Arc::clone(&self.pending_frame_capture);
                            if let Some(renderer) =
                                self.sessions.get_mut(&id).and_then(|s| s.renderer.as_mut())
                            {
                                renderer.compositor_mut().on_frame_capture(move |capture| {
                                    if let Ok(mut slot) = capture_slot.lock() {
                                        *slot = Some(capture.clone());
                                    }
                                });
                            }
                            #[cfg(feature = "trace-capture")]
                            if let Some(recorder) = dt.trace_recorder() {
                                recorder.set_app_name(self.app_title.clone());
                                recorder.set_armed(true);
                                self.trace_recorder = Some(recorder);
                            }
                            self.devtools = Some(dt);
                            self.sync_devtools_windows();
                        }
                        Err(e) => tracing::warn!("Failed to start browser devtools client: {e}"),
                    }
                }
            }

            // Create the menu bar Effect before the primary build Effect so initial
            // drawn menu items and native macOS menus are ready on frame 0.
            #[cfg(feature = "overlays")]
            self.create_menu_bar_effect();
        }

        // Create the build Effect for this window — runs build_fn immediately
        // inside its own WindowAmbient and tracks signal dependencies.
        self.create_build_effect_for(id);
        if let Some(session) = self.sessions.get_mut(&id) {
            session.apply_pending_view();
            session.needs_rebuild.set(false);
        }

        #[cfg(target_arch = "wasm32")]
        if id.is_primary()
            && self.browser_back_enabled
            && self.web_browser_back.is_none()
            && let Some(active_window) = self.sessions.get(&id).map(|s| Rc::clone(&s.active_window))
        {
            self.web_browser_back = install_browser_back(active_window);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn materialize_secondary_window(
        &mut self,
        event_loop: &ActiveEventLoop,
        id: WindowId,
        spec: WindowSpec,
        build: windows::BuildFn,
    ) {
        let attrs = spec.to_window_attributes();
        let renderer_config = spec.renderer_config.clone();
        let (renderer, window) = match pollster::block_on(Renderer::create_window_with_config(
            attrs,
            event_loop,
            renderer_config,
        )) {
            Ok(pair) => pair,
            Err(err) => {
                tracing::error!(window = %id, "secondary window initialization failed: {err}");
                return;
            }
        };
        let winit_id = window.id();
        let mut session = WindowSession::from_spec(spec, build, Instant::now());
        session.set_active_window(Some(Arc::clone(&window)));
        self.sessions.insert(id, session);
        self.winit_to_id.insert(winit_id, id);
        if !self.window_order.contains(&id) {
            self.window_order.push(id);
        }
        self.finish_init_session(id, renderer);
        window.request_redraw();
    }

    /// Processes queued `open_window`, `close_window`, `focus_window`, and
    /// `set_window_title` commands emitted from callbacks or `on_setup`.
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
    fn drain_window_commands(&mut self, event_loop: &ActiveEventLoop) {
        const MAX_ROUNDS: usize = 16;
        for _ in 0..MAX_ROUNDS {
            let commands = self.window_manager.drain_commands();
            if commands.is_empty() {
                break;
            }
            for cmd in commands {
                match cmd {
                    #[cfg(not(target_arch = "wasm32"))]
                    windows::WindowCommand::Open { id, spec, build } => {
                        self.materialize_secondary_window(event_loop, id, *spec, build);
                    }
                    windows::WindowCommand::Close(id) => {
                        #[cfg(not(target_arch = "wasm32"))]
                        self.request_window_close(event_loop, id);
                        #[cfg(target_arch = "wasm32")]
                        {
                            let _ = id;
                        }
                    }
                    windows::WindowCommand::Focus(id) => {
                        if let Some(session) = self.sessions.get(&id)
                            && let Some(window) = &session.window
                        {
                            if window.is_minimized().unwrap_or(false) {
                                window.set_minimized(false);
                            }
                            window.focus_window();
                        }
                    }
                    windows::WindowCommand::SetTitle(id, title) => {
                        if let Some(session) = self.sessions.get_mut(&id) {
                            session.title = title.clone();
                            if let Some(window) = &session.window {
                                window.set_title(&title);
                            }
                        }
                    }
                    windows::WindowCommand::SetMacosChrome(id, chrome) => {
                        if let Some(session) = self.sessions.get_mut(&id) {
                            session.macos_chrome = Some(chrome.clone());
                            if let Some(renderer) = session.renderer.as_mut() {
                                renderer.apply_macos_chrome(chrome);
                            }
                            let clearance = session_titlebar_clearance(session);
                            {
                                let _ambient = crate::window_scope::enter_ambient(&session.ambient);
                                crate::set_titlebar_clearance(clearance);
                            }
                            session.pacer.activity().request_frame();
                            if let Some(window) = &session.window {
                                window.request_redraw();
                            }
                        }
                    }
                    windows::WindowCommand::BeginOutboundDrag(id, payload) => {
                        if let Some(session) = self.sessions.get(&id)
                            && let Some(renderer) = session.renderer.as_ref()
                        {
                            renderer.begin_outbound_drag(&payload);
                        }
                    }
                }
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn check_window_close_allowed(&mut self, id: WindowId) -> bool {
        let Some(session) = self.sessions.get_mut(&id) else {
            return true;
        };
        let _ambient = crate::window_scope::enter_ambient(&session.ambient);
        close_allowed(&mut session.close_fn)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn close_window_now(&mut self, id: WindowId) {
        if let Some(mut session) = self.sessions.remove(&id) {
            if let Some(winit_id) = session.window.as_ref().map(|w| w.id()) {
                self.winit_to_id.remove(&winit_id);
            }
            session.teardown();
        }
        self.window_order.retain(|&existing| existing != id);
        self.window_manager.mark_closed(id);

        if self.focused_window == id {
            self.focused_window = self
                .window_order
                .first()
                .copied()
                .unwrap_or(WindowId::PRIMARY);
        }
        if self.devtools_target == id {
            self.devtools_target = self
                .window_order
                .first()
                .copied()
                .unwrap_or(WindowId::PRIMARY);
            self.sync_devtools_windows();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn request_window_close(&mut self, event_loop: &ActiveEventLoop, id: WindowId) {
        if !self.sessions.contains_key(&id) {
            return;
        }
        if !self.check_window_close_allowed(id) {
            return;
        }

        let exits_app = id.is_primary() && self.close_policy == ClosePolicy::ExitOnPrimaryClose;
        if exits_app {
            let other_ids: Vec<WindowId> = self
                .window_order
                .iter()
                .copied()
                .filter(|&other| other != id)
                .collect();
            for other_id in &other_ids {
                if !self.check_window_close_allowed(*other_id) {
                    return;
                }
            }
            for other_id in other_ids {
                self.close_window_now(other_id);
            }
            let primary_renderer = self
                .sessions
                .get(&WindowId::PRIMARY)
                .and_then(|s| s.renderer.as_ref());
            exit_or_background_app(event_loop, primary_renderer);
            return;
        }

        self.close_window_now(id);
        if self.sessions.is_empty() {
            exit_or_background_app(event_loop, None);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn request_app_quit(&mut self, event_loop: &ActiveEventLoop) {
        let ids: Vec<WindowId> = self.window_order.clone();
        for id in &ids {
            if !self.check_window_close_allowed(*id) {
                return;
            }
        }
        for id in ids.into_iter().filter(|id| !id.is_primary()) {
            self.close_window_now(id);
        }
        let primary_renderer = self
            .sessions
            .get(&WindowId::PRIMARY)
            .and_then(|s| s.renderer.as_ref());
        exit_or_background_app(event_loop, primary_renderer);
    }

    #[cfg(target_arch = "wasm32")]
    fn drain_web_browser_back(&mut self) {
        let Some(web_back) = self.web_browser_back.as_ref() else {
            return;
        };
        let count = web_back.pending_pops.replace(0);
        if count == 0 {
            return;
        }
        let Some(session) = self.sessions.get_mut(&WindowId::PRIMARY) else {
            return;
        };
        let Some(tree) = session.view_tree.as_mut() else {
            return;
        };
        for _ in 0..count {
            let consumed = crate::back::dispatch_back(tree);
            let (has_overlay, has_handler) = crate::back::back_target_flags(tree);
            let action = web_back.machine.borrow_mut().on_dispatch_result(
                consumed,
                has_overlay,
                has_handler,
            );
            apply_browser_back_action(action);
            if consumed {
                session.pacer.activity().request_frame();
            } else {
                break;
            }
        }
    }
}

impl winit::application::ApplicationHandler for RunnerState {
    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        for session in self.sessions.values_mut() {
            session.pacer.observe_suspended(now);
            session.pending_resize = None;
            session.rendering = false;
            if let Some(renderer) = &mut session.renderer {
                renderer.release_surface();
            }
            session.set_active_window(None);
        }
        self.winit_to_id.clear();
        self.sync_devtools_windows();
        event_loop.set_control_flow(ControlFlow::Wait);
    }

    // On wasm the canvas is sized by the page, so the window attributes
    // built here are only consumed by the native path.
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let has_live_window = self.sessions.values().any(|s| s.window.is_some());
        if has_live_window {
            return;
        }

        let Some(attrs) = self
            .sessions
            .get(&WindowId::PRIMARY)
            .map(WindowSession::window_attributes)
        else {
            return;
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.started {
                if let Some(session) = self.sessions.get_mut(&WindowId::PRIMARY)
                    && let Some(renderer) = session.renderer.as_mut()
                {
                    let _ambient = crate::window_scope::enter_ambient(&session.ambient);
                    match renderer.resume_window(attrs, event_loop) {
                        Ok(window) => {
                            let size = window.inner_size();
                            let scale = window.scale_factor() as f32;
                            if size.width > 0 && size.height > 0 && scale > 0.0 {
                                crate::viewport().set(crate::layout::Viewport {
                                    width: size.width as f32 / scale,
                                    height: size.height as f32 / scale,
                                });
                            }
                            crate::set_safe_area_insets(renderer.safe_area_insets());
                            #[cfg(feature = "profiler")]
                            if !self.profiler_target_fps_override
                                && let Some(mh) = window
                                    .current_monitor()
                                    .and_then(|mon| mon.refresh_rate_millihertz())
                            {
                                self.profiler_panel.set_target_fps(mh as f32 / 1000.0);
                            }
                            let winit_id = window.id();
                            session.set_active_window(Some(Arc::clone(&window)));
                            session.pacer.observe_resumed(Instant::now());
                            self.winit_to_id.insert(winit_id, WindowId::PRIMARY);
                            self.sync_devtools_windows();
                            window.request_redraw();
                        }
                        Err(err) => {
                            tracing::error!("renderer resume failed: {err}");
                            self.startup_error = Some(err.into());
                            event_loop.exit();
                        }
                    }
                }
                return;
            }

            let Some(renderer_config) = self
                .sessions
                .get(&WindowId::PRIMARY)
                .map(|s| s.renderer_config.clone())
            else {
                return;
            };
            let (renderer, window) = match pollster::block_on(Renderer::create_window_with_config(
                attrs,
                event_loop,
                renderer_config,
            )) {
                Ok(pair) => pair,
                Err(err) => {
                    tracing::error!("renderer initialization failed: {err}");
                    self.startup_error = Some(err.into());
                    event_loop.exit();
                    return;
                }
            };
            let winit_id = window.id();
            if let Some(primary) = self.sessions.get_mut(&WindowId::PRIMARY) {
                primary.set_active_window(Some(window));
            }
            self.winit_to_id.insert(winit_id, WindowId::PRIMARY);
            #[cfg(target_os = "macos")]
            if self.macos_app_menu.borrow().is_none() {
                match macos_menu::MacOsAppMenu::install(&self.app_title) {
                    Ok(menu) => *self.macos_app_menu.borrow_mut() = Some(menu),
                    Err(err) => tracing::warn!("failed to install macOS app menu: {err}"),
                }
            }
            self.started = true;
            self.finish_init_session(WindowId::PRIMARY, renderer);

            // Materialize declarative initial secondary windows alongside the primary
            // window, plus any windows queued by primary `on_setup`.
            let initial_windows = std::mem::take(&mut self.initial_windows);
            for (spec, build) in initial_windows {
                let id = self.window_manager.alloc_id();
                self.materialize_secondary_window(event_loop, id, spec, build);
            }
            self.drain_window_commands(event_loop);
        }

        #[cfg(target_arch = "wasm32")]
        {
            use winit::platform::web::WindowAttributesExtWebSys;
            let Some((title, renderer_config)) = self
                .sessions
                .get(&WindowId::PRIMARY)
                .map(|s| (s.title.clone(), s.renderer_config.clone()))
            else {
                return;
            };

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
                .with_title(&title)
                .with_inner_size(LogicalSize::new(vp_w, vp_h))
                .with_append(true);

            let window = match event_loop.create_window(attrs) {
                Ok(window) => Arc::new(window),
                Err(e) => {
                    let msg = format!("Failed to create window: {e}");
                    web_sys::console::error_1(&msg.into());
                    return;
                }
            };
            let winit_id = window.id();
            if let Some(primary) = self.sessions.get_mut(&WindowId::PRIMARY) {
                primary.set_active_window(Some(window.clone()));
            }
            self.winit_to_id.insert(winit_id, WindowId::PRIMARY);
            self.started = true;

            {
                use winit::platform::web::WindowExtWebSys;
                if let Some(canvas) = window.canvas() {
                    let style = canvas.style();
                    let _ = style.set_property("width", "100vw");
                    let _ = style.set_property("height", "100vh");
                    let _ = style.set_property("display", "block");
                }
            }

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
        winit_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let Some(win_id) = self.winit_to_id.get(&winit_id).copied() else {
            return;
        };
        let Some(ambient) = self.sessions.get(&win_id).map(|s| Rc::clone(&s.ambient)) else {
            return;
        };
        let _ambient_guard = crate::window_scope::enter_ambient(&ambient);

        let now = Instant::now();
        self.drain_devtools_window_select();

        #[cfg(any(feature = "inspector", feature = "devtools"))]
        let is_devtools_target = win_id == self.devtools_target;

        if let WindowEvent::Focused(focused) = event {
            if let Some(session) = self.sessions.get_mut(&win_id) {
                session.is_focused = focused;
            }
            if focused {
                self.focused_window = win_id;
            }
        }

        let mut tree_consumed = false;
        let key_press_info = if let Some(session) = self.sessions.get_mut(&win_id) {
            session.pacer.observe_window_event(&event, now);
            if matches!(&event, WindowEvent::Focused(_)) {
                session.pacer.activity().request_frame();
            }

            if let Some(f) = &mut session.event_fn {
                f(&event);
            }

            if let Some(renderer) = &mut session.renderer {
                renderer.handle_window_event(&event);
            }

            if let (Some(renderer), Some(tree)) = (&mut session.renderer, &mut session.view_tree) {
                #[cfg(any(feature = "inspector", feature = "devtools"))]
                if is_devtools_target && matches!(event, WindowEvent::CursorMoved { .. }) {
                    let (cx, cy) = renderer.cursor().read();
                    #[cfg(feature = "inspector")]
                    self.inspector_panel.set_cursor_position(cx, cy);
                    #[cfg(all(feature = "devtools", not(feature = "inspector")))]
                    if self.devtools_highlight.is_picking() {
                        self.devtools_highlight.set_cursor_position(cx, cy, tree);
                    }
                }

                #[cfg_attr(
                    not(any(feature = "inspector", feature = "devtools")),
                    allow(unused_mut)
                )]
                let mut inspector_consumed = false;
                #[cfg(any(feature = "inspector", feature = "devtools"))]
                if is_devtools_target {
                    match event {
                        WindowEvent::MouseInput {
                            state: ElementState::Pressed,
                            button: winit::event::MouseButton::Left,
                            ..
                        } => {
                            #[cfg(feature = "inspector")]
                            if self.inspector_panel.handle_click(tree, &mut self.inspector) {
                                inspector_consumed = true;
                                self.inspector_consumed_press = true;
                                session.pacer.activity().request_frame();
                                #[cfg(feature = "devtools")]
                                {
                                    let sel = self.inspector_panel.selected();
                                    self.last_broadcast_selection = sel;
                                    self.devtools_highlight.set_local_selection(sel);
                                    if let Some(dt) = &self.devtools {
                                        dt.broadcast_selection(sel);
                                    }
                                }
                            }
                            #[cfg(all(feature = "devtools", not(feature = "inspector")))]
                            if self.devtools_highlight.is_picking() {
                                let picked = self.devtools_highlight.pick_at_cursor(tree);
                                inspector_consumed = true;
                                self.inspector_consumed_press = true;
                                session.pacer.activity().request_frame();
                                if let Some(dt) = &self.devtools {
                                    dt.broadcast_selection(picked);
                                }
                            }
                        }
                        WindowEvent::MouseInput {
                            state: ElementState::Released,
                            button: winit::event::MouseButton::Left,
                            ..
                        } if std::mem::take(&mut self.inspector_consumed_press) => {
                            inspector_consumed = true;
                        }
                        _ => {}
                    }
                }

                if inspector_consumed {
                    tree_consumed = true;
                } else {
                    let timer_now = Instant::now();
                    if let Some(prev) = session.last_timer_tick.replace(timer_now)
                        && renderer.interaction_state().next_timer_deadline().is_some()
                    {
                        let elapsed = (timer_now - prev).as_secs_f32();
                        renderer.interaction_state_mut().tick_timers(elapsed);
                    }
                    tree_consumed = renderer.dispatch_to_tree(tree, &event);
                    crate::sync_focus_visibility(renderer.interaction_state_mut());
                }
            }

            if let WindowEvent::KeyboardInput {
                event: ref key_event,
                ..
            } = event
                && let PhysicalKey::Code(code) = key_event.physical_key
                && let Some(key) = Key::from_winit(code)
            {
                let pressed = key_event.state == ElementState::Pressed;
                let mods = Modifiers {
                    shift: session.modifiers.shift_key(),
                    ctrl: session.modifiers.control_key(),
                    alt: session.modifiers.alt_key(),
                    meta: session.modifiers.super_key(),
                };
                Some((key, pressed, mods))
            } else {
                None
            }
        } else {
            return;
        };

        self.drain_pending_commands_for(win_id);

        if let Some((key, pressed, mods)) = key_press_info {
            self.dispatch_app_key(win_id, key, pressed, mods, tree_consumed);
        }

        match event {
            WindowEvent::CloseRequested => {
                #[cfg(not(target_arch = "wasm32"))]
                self.request_window_close(event_loop, win_id);
            }

            WindowEvent::KeyboardInput {
                event: ref key_event,
                ..
            } if is_system_back_key(
                &key_event.logical_key,
                key_event.physical_key,
                key_event.state,
                key_event.repeat,
            ) =>
            {
                let consumed = self
                    .sessions
                    .get_mut(&win_id)
                    .and_then(|s| s.view_tree.as_mut())
                    .is_some_and(crate::back::dispatch_back);
                if consumed {
                    if let Some(session) = self.sessions.get_mut(&win_id) {
                        session.pacer.activity().request_frame();
                    }
                } else {
                    #[cfg(target_os = "android")]
                    self.request_window_close(event_loop, win_id);
                }
            }

            WindowEvent::KeyboardInput { .. } => {}

            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: winit::event::MouseButton::Back,
                ..
            } => {
                if let Some(session) = self.sessions.get_mut(&win_id)
                    && session
                        .view_tree
                        .as_mut()
                        .is_some_and(crate::back::dispatch_back)
                {
                    session.pacer.activity().request_frame();
                }
            }

            WindowEvent::Resized(size) => {
                #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
                let mut sync_render = false;
                if let Some(session) = self.sessions.get_mut(&win_id) {
                    if size.width > 0 && size.height > 0 {
                        session.pending_resize = Some((size.width, size.height));
                        #[cfg(not(target_arch = "wasm32"))]
                        if !session.rendering
                            && session.window.is_some()
                            && session.renderer.is_some()
                            && session.view_tree.is_some()
                        {
                            if let Some(renderer) = &mut session.renderer {
                                renderer.sync_live_resize();
                            }
                            session.pacer.activity().clear_pending();
                            sync_render = true;
                        }
                    }
                    if !sync_render && let Some(window) = &session.window {
                        window.request_redraw();
                    }
                }
                if sync_render {
                    self.render_frame(event_loop, win_id, now);
                }
            }

            WindowEvent::RedrawRequested => {
                self.render_frame(event_loop, win_id, now);
            }

            WindowEvent::ModifiersChanged(mods) => {
                if let Some(session) = self.sessions.get_mut(&win_id) {
                    session.modifiers = mods.state();
                }
            }

            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::HoveredFile(path) => {
                if let Some(session) = self.sessions.get_mut(&win_id)
                    && let Some(f) = &mut session.file_drop_fn
                {
                    f(FileDropEvent::Hovered { path });
                }
            }

            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::DroppedFile(path) => {
                if let Some(session) = self.sessions.get_mut(&win_id)
                    && let Some(f) = &mut session.file_drop_fn
                {
                    f(FileDropEvent::Dropped { path });
                }
            }

            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::HoveredFileCancelled => {
                if let Some(session) = self.sessions.get_mut(&win_id)
                    && let Some(f) = &mut session.file_drop_fn
                {
                    f(FileDropEvent::Cancelled);
                }
            }

            _ => {}
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: ()) {
        // Woken by MainThreadSender, async Resource completion, or WindowManager.
        // Request a frame on the focused (or first open) window so RedrawRequested
        // drains main_thread_rx / async tasks and about_to_wait drains window commands.
        let target = if self.sessions.contains_key(&self.focused_window) {
            Some(self.focused_window)
        } else {
            self.window_order.first().copied()
        };
        if let Some(id) = target
            && let Some(session) = self.sessions.get_mut(&id)
        {
            session.pacer.activity().request_frame();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_os = "macos")]
        {
            let drained = self
                .macos_app_menu
                .borrow()
                .as_ref()
                .map(macos_menu::MacOsAppMenu::drain_events);
            if let Some(events) = drained {
                if events.quit_requested {
                    request_close();
                }
                #[cfg(feature = "overlays")]
                if !events.actions.is_empty() {
                    let focus_ambient = self
                        .sessions
                        .get(&self.focused_window)
                        .or_else(|| self.sessions.values().next())
                        .map(|s| Rc::clone(&s.ambient));
                    let _guard = focus_ambient
                        .as_ref()
                        .map(crate::window_scope::enter_ambient);
                    for action in events.actions {
                        action();
                    }
                    if let Some(session) = self.sessions.get_mut(&self.focused_window) {
                        session.pacer.activity().request_frame();
                    } else if let Some(session) = self.sessions.values_mut().next() {
                        session.pacer.activity().request_frame();
                    }
                }
            }
        }

        // Drain any commands queued in the focused window's (or any open window's) ambient.
        let open_ids: Vec<WindowId> = self.window_order.clone();
        for id in &open_ids {
            self.drain_pending_commands_for(*id);
        }

        // Process queued open_window / close_window / focus_window / set_window_title calls.
        self.drain_window_commands(event_loop);
        self.drain_devtools_window_select();
        #[cfg(all(
            feature = "devtools",
            not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
        ))]
        if self
            .devtools_wake_pending
            .swap(false, std::sync::atomic::Ordering::AcqRel)
        {
            let target = if self.sessions.contains_key(&self.devtools_target) {
                self.devtools_target
            } else {
                self.window_order
                    .first()
                    .copied()
                    .unwrap_or(WindowId::PRIMARY)
            };
            if let Some(session) = self.sessions.get_mut(&target) {
                session.pacer.activity().request_frame();
            }
        }
        self.sync_devtools_windows();

        // Acted on here, not inside `request_close`: its caller is a handler
        // still running, which may hold the app state `on_close` reads.
        #[cfg(not(target_arch = "wasm32"))]
        if take_close_request() {
            self.request_app_quit(event_loop);
        }

        let live_ids: Vec<WindowId> = self
            .window_order
            .iter()
            .copied()
            .filter(|id| {
                self.sessions
                    .get(id)
                    .is_some_and(|session| session.window.is_some())
            })
            .collect();

        if live_ids.is_empty() {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }

        let now = Instant::now();
        let interval_wake = next_interval_wake(&self.intervals);

        #[cfg(feature = "devtools")]
        let devtools_capturing = self
            .devtools
            .as_ref()
            .is_some_and(|dt| dt.frame_capture_enabled());
        #[cfg(not(feature = "devtools"))]
        let devtools_capturing = false;

        #[cfg(feature = "profiler")]
        let profiler_wake = self.profiler_panel.next_refresh_deadline();
        #[cfg(not(feature = "profiler"))]
        let profiler_wake: Option<Instant> = None;

        let mut any_render = false;
        let mut earliest_deadline: Option<Instant> = None;

        for (idx, id) in live_ids.iter().copied().enumerate() {
            let Some(session) = self.sessions.get_mut(&id) else {
                continue;
            };
            let _ambient = crate::window_scope::enter_ambient(&session.ambient);

            // Restore pipelined presentation as soon as an interactive live-resize
            // modal loop exits (AppKit emits no `Resized` event on mouse release).
            if let Some(renderer) = &mut session.renderer {
                renderer.sync_live_resize();
            }

            if session.needs_rebuild.get() || session.wake_requested.replace(false) {
                session.pacer.activity().request_frame();
            }

            let is_devtools_target = id == self.devtools_target;
            // Assign app-level `on_interval` wake to the first live window so
            // due intervals always wake the loop even if primary closed under
            // `ExitWhenAllClosed`.
            let win_interval_wake = if idx == 0 { interval_wake } else { None };
            let win_profiler_wake = if is_devtools_target {
                profiler_wake
            } else {
                None
            };
            let external_deadline = session.next_external_deadline(
                self.start_time,
                now,
                win_interval_wake,
                win_profiler_wake,
            );

            let pace = session.pacer.decide(
                now,
                DecideInputs {
                    animations_active: session.animations_active,
                    has_continuous: session.has_continuous_animations
                        || session.continuous_redraw
                        || (is_devtools_target && devtools_capturing),
                    external_deadline,
                },
            );

            match pace {
                Pace::Render => {
                    any_render = true;
                    if let Some(window) = &session.window {
                        window.request_redraw();
                    }
                }
                Pace::WakeAt(deadline) => {
                    earliest_deadline = Some(match earliest_deadline {
                        Some(prev) => prev.min(deadline),
                        None => deadline,
                    });
                }
                Pace::Sleep => {}
            }
        }

        if !any_render {
            match earliest_deadline {
                Some(deadline) => event_loop.set_control_flow(ControlFlow::WaitUntil(deadline)),
                None => event_loop.set_control_flow(ControlFlow::Wait),
            }
        }
    }
}

impl RunnerState {
    /// Executes the full frame pipeline for window `win_id` (ingest, rebuild,
    /// tick, layout, render, and post-present bookkeeping).
    #[cfg_attr(
        any(not(feature = "devtools"), target_os = "android", target_os = "ios"),
        allow(unused_variables)
    )]
    fn render_frame(&mut self, event_loop: &ActiveEventLoop, win_id: WindowId, now: Instant) {
        // On web, pick up async-initialized renderer for the primary window.
        #[cfg(target_arch = "wasm32")]
        if win_id.is_primary() {
            let needs_renderer = self
                .sessions
                .get(&win_id)
                .is_some_and(|s| s.renderer.is_none());
            if needs_renderer {
                let pending = self.web_pending_init.borrow_mut().take();
                if let Some(renderer) = pending {
                    self.finish_init_session(win_id, renderer);
                    if let Some(session) = self.sessions.get_mut(&win_id)
                        && let (Some(window), Some(renderer)) =
                            (&session.window, &mut session.renderer)
                    {
                        let size = window.inner_size();
                        renderer.resize(size.width, size.height);
                    }
                }
                let still_missing = self
                    .sessions
                    .get(&win_id)
                    .is_some_and(|s| s.renderer.is_none());
                if still_missing {
                    if let Some(window) = self.sessions.get(&win_id).and_then(|s| s.window.as_ref())
                    {
                        window.request_redraw();
                    }
                    return;
                }
            }
        }

        let Some(ambient) = self.sessions.get(&win_id).map(|s| Rc::clone(&s.ambient)) else {
            return;
        };
        let _ambient_guard = crate::window_scope::enter_ambient(&ambient);

        if self
            .sessions
            .get(&win_id)
            .is_none_or(|s| s.window.is_none())
        {
            return;
        }

        if let Some(renderer) = self
            .sessions
            .get_mut(&win_id)
            .and_then(|s| s.renderer.as_mut())
        {
            renderer.sync_live_resize();
        }

        // Drain main-thread callback channel (background task results)
        // and completed async `lumina::Resource` tasks before rebuild.
        #[cfg(not(target_arch = "wasm32"))]
        while let Ok(f) = self.main_thread_rx.try_recv() {
            f();
        }
        lumina::drain_async_tasks();
        self.drain_pending_commands_for(win_id);
        #[cfg(target_arch = "wasm32")]
        if win_id.is_primary() {
            self.drain_web_browser_back();
        }

        self.drain_devtools_window_select();

        #[cfg_attr(
            not(any(
                feature = "inspector",
                feature = "devtools",
                feature = "profiler",
                feature = "trace-capture"
            )),
            allow(unused_variables)
        )]
        let is_devtools_target = win_id == self.devtools_target;

        // Replay input a devtools client (the MCP server) injected,
        // before this frame's rebuild and layout.
        #[cfg(all(
            feature = "devtools",
            not(any(target_os = "android", target_os = "ios"))
        ))]
        if is_devtools_target
            && let Some(window_id) = self
                .sessions
                .get(&win_id)
                .and_then(|s| s.window.as_ref())
                .map(|w| w.id())
        {
            let injected = match &self.devtools {
                Some(dt) => dt.drain_input(
                    self.sessions
                        .get_mut(&win_id)
                        .and_then(|s| s.renderer.as_mut()),
                ),
                None => Vec::new(),
            };
            for input in injected {
                match input {
                    lumina_devtools::InjectedInput::Window(event) => {
                        winit::application::ApplicationHandler::window_event(
                            self, event_loop, window_id, event,
                        );
                    }
                    lumina_devtools::InjectedInput::Text(event) => {
                        let key_info = match &event {
                            lumina::api::TextInputEvent::Key(lumina::KeyEvent::Down {
                                key,
                                modifiers,
                            }) => Some((*key, true, *modifiers)),
                            lumina::api::TextInputEvent::Key(lumina::KeyEvent::Up {
                                key,
                                modifiers,
                            }) => Some((*key, false, *modifiers)),
                            _ => None,
                        };
                        let tree_consumed = if let Some(session) = self.sessions.get_mut(&win_id)
                            && let (Some(renderer), Some(tree)) =
                                (&mut session.renderer, &mut session.view_tree)
                        {
                            renderer.dispatch_text_input(tree, event)
                        } else {
                            false
                        };
                        if let Some((key, pressed, mods)) = key_info {
                            self.dispatch_app_key(win_id, key, pressed, mods, tree_consumed);
                        }
                    }
                    _ => {}
                }
            }
        }

        // Drain remote inspector commands, apply live-editing overrides,
        // and clear stale remote highlights & live overrides once all
        // tools disconnect.
        #[cfg(all(
            feature = "devtools",
            not(any(target_os = "android", target_os = "ios"))
        ))]
        if is_devtools_target && let Some(dt) = &self.devtools {
            for cmd in dt.drain_inspector_commands() {
                let selection_change = self.devtools_highlight.apply_command(&cmd);
                if let Some(tree) = self
                    .sessions
                    .get_mut(&win_id)
                    .and_then(|s| s.view_tree.as_mut())
                {
                    devtools_highlight::handle_live_edit_command(
                        &cmd,
                        tree,
                        dt,
                        self.devtools_highlight.selected(),
                    );
                }
                #[cfg(feature = "inspector")]
                if let Some(new_sel) = selection_change {
                    self.last_broadcast_selection = new_sel;
                    match new_sel {
                        Some(id) => self.inspector_panel.select(id),
                        None => self.inspector_panel.clear_selection(),
                    }
                }
                #[cfg(not(feature = "inspector"))]
                let _ = selection_change;
            }
            if dt.connected_clients() == 0
                && let Some(tree) = self
                    .sessions
                    .get_mut(&win_id)
                    .and_then(|s| s.view_tree.as_mut())
            {
                if self.devtools_highlight.has_active_target() {
                    self.devtools_highlight.clear_all(tree);
                }
                tree.clear_all_live_properties();
            }
        }

        let Some(session) = self.sessions.get_mut(&win_id) else {
            return;
        };

        let _trace_frame_span = session.renderer.as_ref().map(|r| {
            let (rw, rh) = r.size();
            lumina::trace_frame_span(
                r.compositor().frame_number(),
                rw.max(0.0) as u32,
                rh.max(0.0) as u32,
            )
            .entered()
        });

        #[cfg(feature = "profiler")]
        if let Some(renderer) = &mut session.renderer {
            renderer.begin_profiler_frame();
        }

        if let Some(renderer) = &mut session.renderer {
            crate::follow_renderer(renderer);
        }

        #[cfg(feature = "profiler")]
        let rebuild_start = Instant::now();
        #[cfg(feature = "profiler")]
        let did_rebuild = session.needs_rebuild.get();

        if session.needs_rebuild.get() {
            session.needs_rebuild.set(false);
            session.apply_pending_view();
        }

        #[cfg(feature = "profiler")]
        let rebuild_dur = rebuild_start.elapsed();

        #[cfg(feature = "inspector")]
        if is_devtools_target && let Some(tree) = &mut session.view_tree {
            self.inspector_panel.update(tree, &mut self.inspector);
            #[cfg(feature = "devtools")]
            {
                let sel = self.inspector_panel.selected();
                if sel != self.last_broadcast_selection {
                    self.last_broadcast_selection = sel;
                    self.devtools_highlight.set_local_selection(sel);
                    if let Some(dt) = &self.devtools {
                        dt.broadcast_selection(sel);
                    }
                }
            }
        }

        #[cfg(feature = "profiler")]
        if is_devtools_target
            && let (Some(renderer), Some(tree)) = (&session.renderer, &mut session.view_tree)
        {
            self.profiler_panel
                .update(tree, renderer.compositor().profiler());
        }

        #[cfg(feature = "trace-viewer")]
        if is_devtools_target && let Some(tree) = &mut session.view_tree {
            self.trace_scope_panel.update(tree);
        }

        let resumed = session.pacer.take_resume_pending();
        if session.pacer.activity().was_idle() || resumed {
            session.engine.reset_after_idle();
        }

        #[cfg(feature = "profiler")]
        let tick_start = Instant::now();

        let mut frame_dt = 0.0_f32;

        if let (Some(renderer), Some(tree)) = (&mut session.renderer, &mut session.view_tree) {
            session.engine.update_timing();
            let dt = session.engine.tick_rate().as_secs_f32();

            let timer_now = Instant::now();
            let timer_dt = session
                .last_timer_tick
                .replace(timer_now)
                .map_or(dt, |prev| (timer_now - prev).as_secs_f32());
            renderer.interaction_state_mut().tick_timers(timer_dt);

            tree.tick_scroll_offsets();

            let mut animations_active = false;
            while session.engine.consume_tick() {
                animations_active |= step_fixed_tick(
                    dt,
                    renderer.interaction_state_mut(),
                    tree,
                    &mut session.tick_fns,
                );
                frame_dt += dt;
            }
            session.animations_active =
                animations_active || crate::scroll_registry::any_animating();
            session.has_continuous_animations = tree.has_continuous_animations();

            fire_due_intervals(&mut self.intervals, Instant::now());

            if session.ime_active {
                let elapsed = self.start_time.elapsed().as_millis() as u64;
                let phase = (elapsed / 500).is_multiple_of(2);
                if phase != session.last_blink_phase {
                    session.last_blink_phase = phase;
                    crate::component::without_redraw_request(
                        crate::widgets::text_edit_common::advance_caret_blink,
                    );
                }
            }

            run_post_tick(tree, &mut session.after_tick_fns, &mut session.frame_fns);
        }

        #[cfg(feature = "profiler")]
        let tick_dur = tick_start.elapsed();

        if session.rendering {
            return;
        }

        if let Some((w, h)) = session.pending_resize.take() {
            if let Some(window) = &session.window {
                let scale = window.scale_factor() as f32;
                crate::viewport().set(crate::layout::Viewport {
                    width: w as f32 / scale,
                    height: h as f32 / scale,
                });
            }
            if session.needs_rebuild.get() {
                session.needs_rebuild.set(false);
                session.apply_pending_view();
            }
        }

        if let Some(renderer) = &session.renderer {
            crate::set_safe_area_insets(renderer.safe_area_insets());
            crate::set_titlebar_clearance(session_titlebar_clearance(session));
            if session.needs_rebuild.get() {
                session.needs_rebuild.set(false);
                session.apply_pending_view();
            }
        }

        let Some(renderer) = &mut session.renderer else {
            return;
        };
        let Some(tree) = &mut session.view_tree else {
            return;
        };

        #[cfg(feature = "profiler")]
        let layout_start = Instant::now();

        renderer.set_design_tokens(ThemeContext::current_theme_untracked().tokens());
        let (w, h) = renderer.size();
        #[cfg(feature = "profiler")]
        let view_tree_layout_start = Instant::now();
        if let Err(e) = renderer.layout_view_tree(tree, w, h, frame_dt) {
            eprintln!("Layout error: {e}");
        }
        #[cfg(feature = "profiler")]
        let view_tree_layout_dur = view_tree_layout_start.elapsed();

        #[cfg(feature = "profiler")]
        let resolve_images_start = Instant::now();
        renderer.resolve_images(tree);
        #[cfg(feature = "profiler")]
        let resolve_images_dur = resolve_images_start.elapsed();

        #[cfg(feature = "profiler")]
        let post_layout_start = Instant::now();
        let scale_factor = renderer.scale_factor();
        session.animations_active |= run_post_layout(
            tree,
            renderer.interaction_state_mut(),
            frame_dt,
            scale_factor,
            &mut session.shared_on_complete,
            &mut session.after_layout_fns,
        );
        #[cfg(feature = "profiler")]
        let post_layout_dur = post_layout_start.elapsed();

        #[cfg(all(
            feature = "devtools",
            not(any(target_os = "android", target_os = "ios"))
        ))]
        if is_devtools_target {
            self.devtools_highlight.sync_overlay(tree, (w, h));
        }

        #[cfg(feature = "profiler")]
        let pending_overlays_start = Instant::now();
        match renderer.layout_pending_overlays(tree, w, h) {
            Ok(true) => renderer.resolve_images(tree),
            Ok(false) => {}
            Err(e) => eprintln!("Overlay layout error: {e}"),
        }
        #[cfg(feature = "profiler")]
        let pending_overlays_dur = pending_overlays_start.elapsed();

        #[cfg(target_arch = "wasm32")]
        if win_id.is_primary()
            && let Some(web_back) = self.web_browser_back.as_ref()
        {
            let (has_overlay, has_handler) = crate::back::back_target_flags(tree);
            let action = web_back
                .machine
                .borrow_mut()
                .sync_targets(has_overlay, has_handler);
            apply_browser_back_action(action);
        }

        #[cfg(feature = "profiler")]
        let layout_dur = layout_start.elapsed();

        #[cfg(feature = "trace-capture")]
        if is_devtools_target
            && let Some(ref recorder) = self.trace_recorder
            && recorder.is_armed()
            && (session.needs_rebuild.get() || renderer.compositor().frame_number() % 15 == 0)
        {
            recorder.record_wireframe(tree);
        }

        #[cfg(feature = "profiler")]
        {
            let profiler = renderer.compositor().profiler();
            profiler.record_phase("app:rebuild", rebuild_dur);
            profiler.record_phase("app:tick", tick_dur);
            profiler.record_phase("app:layout", layout_dur);
            profiler.record_phase("layout:view_tree", view_tree_layout_dur);
            profiler.record_phase("layout:resolve_images", resolve_images_dur);
            profiler.record_phase("layout:post_layout", post_layout_dur);
            profiler.record_phase("layout:pending_overlays", pending_overlays_dur);

            let build_phases = crate::drain_build_phases();
            for &(label, dur) in &build_phases {
                profiler.record_phase(label, dur);
            }

            if did_rebuild {
                tracing::debug!(
                    window = %win_id,
                    rebuild_us = rebuild_dur.as_micros() as u64,
                    tick_us = tick_dur.as_micros() as u64,
                    layout_us = layout_dur.as_micros() as u64,
                    "rebuild frame"
                );
                for (label, dur) in &build_phases {
                    tracing::debug!(phase = label, us = dur.as_micros() as u64, "  build phase");
                }
            }
        }

        session.foreign_textures.flush_renderer(renderer);

        let clear_color = resolve_clear_color(session.background.as_ref(), session.transparent);

        let time = session.pacer.time(now);
        let alpha = session.engine.interpolation_alpha();
        session.rendering = true;
        let frame_result = renderer.frame(clear_color, time);
        session.pacer.observe_frame_result(&frame_result, now);
        let result = frame_result.map(|frame| {
            frame
                .interpolation_alpha(alpha)
                .animated_view_tree(tree)
                .present()
        });
        session.rendering = false;

        crate::follow_renderer(renderer);

        match result {
            Ok(Ok(output)) => {
                crate::sync_text_hit_cache_from(renderer.text_hit_caches());
                crate::set_safe_area_insets(renderer.safe_area_insets());

                reveal_focused_widget(
                    renderer,
                    tree,
                    &mut session.reveal_insets,
                    &mut session.reveal_focused,
                );

                if let Some(key) = tree.take_reveal_request()
                    && let Some(visible) = unobscured_region(renderer, tree)
                {
                    reveal_in_tree(tree, &key, visible);
                }

                let was_ime_active = session.ime_active;
                session.ime_active = output.ime_allowed;
                if !was_ime_active && output.ime_allowed {
                    let elapsed = self.start_time.elapsed().as_millis() as u64;
                    session.last_blink_phase = (elapsed / 500).is_multiple_of(2);
                }
            }
            Ok(Err(e)) if !is_transient_surface_error(&e) => {
                eprintln!("Render error: {e}")
            }
            Err(e) if !is_transient_surface_error(&e) => {
                eprintln!("Frame error: {e}")
            }
            Ok(Err(_)) | Err(_) => {}
        }

        if session.pending_resize.is_some()
            && let Some(window) = &session.window
        {
            window.request_redraw();
        }

        #[cfg(all(
            feature = "devtools",
            not(any(target_os = "android", target_os = "ios"))
        ))]
        if is_devtools_target && let (Some(dt), Some(tree)) = (&self.devtools, &session.view_tree) {
            if let Ok(mut slot) = self.pending_frame_capture.lock()
                && let Some(capture) = slot.take()
            {
                #[cfg(feature = "profiler")]
                let profile = session
                    .renderer
                    .as_ref()
                    .and_then(|r| r.compositor().profiler().latest());
                #[cfg(not(feature = "profiler"))]
                let profile: Option<&lumina::FrameProfile> = None;
                dt.broadcast_frame_capture_with_profile(&capture, profile);
            }
            dt.tick(tree, session.renderer.as_mut());
        }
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
            | RenderError::SurfaceDetached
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
        let is_rtl = state.direction().is_rtl();
        // Clamp-aware application: predict the actual shift so outer
        // containers pick up what an inner container couldn't reveal.
        let max_y = (state.content_height() - state.viewport_height()).max(0.0);
        let max_x = (state.content_width() - state.viewport_width()).max(0.0);
        let logical_dx = if is_rtl { -dx } else { dx };
        let applied_y = (state.offset() + dy).clamp(0.0, max_y) - state.offset();
        let applied_logical_x =
            (state.offset_x() + logical_dx).clamp(0.0, max_x) - state.offset_x();
        if applied_logical_x == 0.0 && applied_y == 0.0 {
            continue;
        }
        if applied_y != 0.0 {
            state.scroll_to(state.offset() + applied_y, true);
        }
        if applied_logical_x != 0.0 {
            state.scroll_to_x(state.offset_x() + applied_logical_x, true);
        }
        signal.set(state);
        // In LTR, +offset_x shifts content left (-x); in RTL, +offset_x shifts content right (+x).
        let physical_dx = if is_rtl {
            -applied_logical_x
        } else {
            applied_logical_x
        };
        rect.x -= physical_dx;
        rect.y -= applied_y;
    }
}

/// Parses a `lumina-devtools` wire window identifier (`"primary"` or
/// `"window-<n>"`, matching [`WindowId`]'s `Display` format).
#[cfg_attr(
    not(any(
        test,
        all(
            feature = "devtools",
            not(any(target_os = "android", target_os = "ios"))
        )
    )),
    allow(dead_code)
)]
fn parse_devtools_window_id(wire_id: &str) -> Option<WindowId> {
    if wire_id == "primary" {
        return Some(WindowId::PRIMARY);
    }
    let raw = wire_id.strip_prefix("window-")?.parse::<u64>().ok()?;
    (raw > 0).then(|| WindowId::from_raw(raw))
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
    fn an_app_blends_in_srgb_and_keeps_the_engines_other_defaults() {
        let builder = crate::app("Test").build(|_cx| View::new());
        let config = &builder.renderer_config;
        assert_eq!(config.blend_space, lumina::BlendSpace::Srgb);
        assert_eq!(config.color_gamut, lumina::ColorGamut::Srgb);
        assert_eq!(
            (
                config.glyph_hinting,
                config.glyph_dilation,
                config.glyph_contrast,
                config.max_backdrop_regions,
                config.glyph_atlas_size,
                config.glyph_atlas_max_size
            ),
            (None, None, None, None, None, None),
            "the engine's own defaults"
        );
    }

    #[test]
    fn renderer_options_reach_the_renderer_config() {
        let builder = crate::app("Test")
            .glyph_hinting(lumina::GlyphHinting::Unhinted)
            .glyph_dilation(lumina::GlyphDilation::ByInkAndSize)
            .glyph_contrast(lumina::GlyphContrast::DirectWrite)
            .blend_space(lumina::BlendSpace::Linear)
            .color_gamut(lumina::ColorGamut::DisplayP3)
            .max_backdrop_regions(12)
            .glyph_atlas_size(2048)
            .glyph_atlas_max_size(8192)
            .build(|_cx| View::new());
        let config = &builder.renderer_config;
        assert_eq!(config.color_gamut, lumina::ColorGamut::DisplayP3);
        assert_eq!(config.glyph_hinting, Some(lumina::GlyphHinting::Unhinted));
        assert_eq!(
            config.glyph_dilation,
            Some(lumina::GlyphDilation::ByInkAndSize)
        );
        assert_eq!(
            config.glyph_contrast,
            Some(lumina::GlyphContrast::DirectWrite)
        );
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

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_close_request_is_taken_once() {
        assert!(!take_close_request(), "nothing has asked to close");

        request_close();
        request_close();

        assert!(take_close_request());
        assert!(
            !take_close_request(),
            "a request the runner has answered must not close the window later"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_window_with_no_close_handler_may_close() {
        assert!(close_allowed(&mut None));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_close_handler_decides_each_time_it_is_asked() {
        let asked = Rc::new(Cell::new(0u32));
        let builder = crate::app("Test")
            .on_close({
                let asked = asked.clone();
                move || {
                    asked.set(asked.get() + 1);
                    asked.get() > 1
                }
            })
            .build(|_cx| View::new());
        let mut close_fn = builder.close_fn;

        assert!(!close_allowed(&mut close_fn), "the first answer is no");
        assert!(close_allowed(&mut close_fn), "the second answer is yes");
        assert_eq!(asked.get(), 2);
    }

    #[test]
    fn on_before_unload_compiles_cross_platform() {
        let _builder = crate::app("Test")
            .on_before_unload(|| UnloadDecision::Prompt)
            .build(|_cx| View::new());
    }

    #[test]
    fn browser_back_defaults_true_and_allows_opt_out() {
        let default_builder = crate::app("Test").build(|_cx| View::new());
        assert!(default_builder.browser_back_enabled);

        let opted_out = crate::app("Test")
            .browser_back(false)
            .build(|_cx| View::new());
        assert!(!opted_out.browser_back_enabled);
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

    #[test]
    fn tree_consumed_suppresses_non_global_shortcuts() {
        let fired = Rc::new(Cell::new(false));
        let fired_clone = fired.clone();
        let mut shortcuts = vec![ShortcutEntry {
            action_id: None,
            shortcut: Shortcut::key_only(Key::S),
            name: "Save".into(),
            handler: Box::new(move || fired_clone.set(true)),
            global: false,
        }];
        let actions = ActionRegistry::new();
        let mut key_fns = Vec::new();
        let mut interceptors = Vec::new();

        dispatch_app_key_core(
            &mut key_fns,
            &mut interceptors,
            &mut shortcuts,
            &actions,
            #[cfg(feature = "overlays")]
            &[],
            None,
            None,
            Key::S,
            true,
            Modifiers::none(),
            true,
        );
        assert!(
            !fired.get(),
            "consumed tree key must not trigger non-global shortcut"
        );

        dispatch_app_key_core(
            &mut key_fns,
            &mut interceptors,
            &mut shortcuts,
            &actions,
            #[cfg(feature = "overlays")]
            &[],
            None,
            None,
            Key::S,
            true,
            Modifiers::none(),
            false,
        );
        assert!(fired.get(), "unconsumed key should trigger shortcut");
    }

    #[test]
    fn on_shortcut_key_claims_or_falls_through() {
        let intercepted = Rc::new(Cell::new(0u32));
        let fallback = Rc::new(Cell::new(0u32));
        let ic = intercepted.clone();
        let fc = fallback.clone();

        let builder = crate::app("Test")
            .on_shortcut_key(move |key, _mods| {
                if key == Key::S {
                    ic.set(ic.get() + 1);
                    true
                } else {
                    false
                }
            })
            .shortcut(Shortcut::key_only(Key::S), "Save", {
                let fc = fc.clone();
                move || fc.set(fc.get() + 1)
            })
            .shortcut(Shortcut::key_only(Key::D), "Delete", move || {
                fc.set(fc.get() + 1);
            })
            .build(|_cx| View::new());

        let mut key_fns = builder.key_event_fns;
        let mut interceptors = builder.shortcut_interceptors;
        let mut shortcuts = builder.shortcuts;
        let actions = builder.actions;

        dispatch_app_key_core(
            &mut key_fns,
            &mut interceptors,
            &mut shortcuts,
            &actions,
            #[cfg(feature = "overlays")]
            &[],
            None,
            None,
            Key::S,
            true,
            Modifiers::none(),
            false,
        );
        assert_eq!(intercepted.get(), 1);
        assert_eq!(fallback.get(), 0, "claimed key must skip static shortcut");

        dispatch_app_key_core(
            &mut key_fns,
            &mut interceptors,
            &mut shortcuts,
            &actions,
            #[cfg(feature = "overlays")]
            &[],
            None,
            None,
            Key::D,
            true,
            Modifiers::none(),
            false,
        );
        assert_eq!(intercepted.get(), 1);
        assert_eq!(fallback.get(), 1, "unclaimed key should fall through");
    }

    #[test]
    fn action_registry_live_remaps_unbinds_and_resets_dispatch() {
        let count = Rc::new(Cell::new(0u32));
        let c = count.clone();
        let actions = ActionRegistry::new();

        let builder = crate::app("Test")
            .with_actions(actions.clone())
            .action(
                ActionSpec::new("edit.delete", "Delete")
                    .category("Edit")
                    .default_shortcut(Shortcut::key_only(Key::Backspace))
                    .alternate_shortcut(Shortcut::key_only(Key::Delete)),
                move || c.set(c.get() + 1),
            )
            .build(|_cx| View::new());

        let mut key_fns = builder.key_event_fns;
        let mut interceptors = builder.shortcut_interceptors;
        let mut shortcuts = builder.shortcuts;

        // Default and alternate both fire initially.
        dispatch_app_key_core(
            &mut key_fns,
            &mut interceptors,
            &mut shortcuts,
            &actions,
            #[cfg(feature = "overlays")]
            &[],
            None,
            None,
            Key::Backspace,
            true,
            Modifiers::none(),
            false,
        );
        dispatch_app_key_core(
            &mut key_fns,
            &mut interceptors,
            &mut shortcuts,
            &actions,
            #[cfg(feature = "overlays")]
            &[],
            None,
            None,
            Key::Delete,
            true,
            Modifiers::none(),
            false,
        );
        assert_eq!(count.get(), 2);

        // Remap to Key::X: old default and alternate stop firing, new binding fires.
        assert!(actions.set_shortcut(ActionId("edit.delete"), Some(Shortcut::key_only(Key::X))));
        dispatch_app_key_core(
            &mut key_fns,
            &mut interceptors,
            &mut shortcuts,
            &actions,
            #[cfg(feature = "overlays")]
            &[],
            None,
            None,
            Key::Backspace,
            true,
            Modifiers::none(),
            false,
        );
        dispatch_app_key_core(
            &mut key_fns,
            &mut interceptors,
            &mut shortcuts,
            &actions,
            #[cfg(feature = "overlays")]
            &[],
            None,
            None,
            Key::Delete,
            true,
            Modifiers::none(),
            false,
        );
        assert_eq!(count.get(), 2);
        dispatch_app_key_core(
            &mut key_fns,
            &mut interceptors,
            &mut shortcuts,
            &actions,
            #[cfg(feature = "overlays")]
            &[],
            None,
            None,
            Key::X,
            true,
            Modifiers::none(),
            false,
        );
        assert_eq!(count.get(), 3);

        // Unbind: nothing fires.
        assert!(actions.set_shortcut(ActionId("edit.delete"), None));
        dispatch_app_key_core(
            &mut key_fns,
            &mut interceptors,
            &mut shortcuts,
            &actions,
            #[cfg(feature = "overlays")]
            &[],
            None,
            None,
            Key::X,
            true,
            Modifiers::none(),
            false,
        );
        assert_eq!(count.get(), 3);

        // Reset restores default + alternate.
        assert!(actions.reset(ActionId("edit.delete")));
        dispatch_app_key_core(
            &mut key_fns,
            &mut interceptors,
            &mut shortcuts,
            &actions,
            #[cfg(feature = "overlays")]
            &[],
            None,
            None,
            Key::Backspace,
            true,
            Modifiers::none(),
            false,
        );
        assert_eq!(count.get(), 4);
    }

    #[test]
    fn transient_surface_error_classifies_detached_and_permanent_errors() {
        assert!(is_transient_surface_error(&RenderError::SurfaceDetached));
        assert!(is_transient_surface_error(&RenderError::SurfaceOccluded));
        assert!(is_transient_surface_error(&RenderError::SurfaceAcquire(
            SurfaceFailure::Lost,
        )));
        assert!(!is_transient_surface_error(&RenderError::OffscreenSurface));
        assert!(!is_transient_surface_error(
            &RenderError::IncompatibleSurfaceFormat {
                expected: wgpu::TextureFormat::Bgra8UnormSrgb,
            },
        ));
        assert!(!is_transient_surface_error(&RenderError::AdapterRequest));
    }

    #[test]
    fn system_back_key_matches_android_and_browser_back() {
        use winit::keyboard::{
            Key as WinitKey, KeyCode, NamedKey, NativeKey, NativeKeyCode, PhysicalKey,
        };

        // Android `Keycode::Back` (AKEYCODE_BACK = 4) maps to
        // `NamedKey::BrowserBack` with `PhysicalKey::Unidentified`.
        assert!(is_system_back_key(
            &WinitKey::Named(NamedKey::BrowserBack),
            PhysicalKey::Unidentified(NativeKeyCode::Android(4)),
            ElementState::Pressed,
            false,
        ));
        assert!(is_system_back_key(
            &WinitKey::Named(NamedKey::GoBack),
            PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
            ElementState::Pressed,
            false,
        ));
        // Desktop/web keyboard with a physical BrowserBack key.
        assert!(is_system_back_key(
            &WinitKey::Unidentified(NativeKey::Unidentified),
            PhysicalKey::Code(KeyCode::BrowserBack),
            ElementState::Pressed,
            false,
        ));
        // Key release and repeats must not fire back.
        assert!(!is_system_back_key(
            &WinitKey::Named(NamedKey::BrowserBack),
            PhysicalKey::Unidentified(NativeKeyCode::Android(4)),
            ElementState::Released,
            false,
        ));
        assert!(!is_system_back_key(
            &WinitKey::Named(NamedKey::BrowserBack),
            PhysicalKey::Unidentified(NativeKeyCode::Android(4)),
            ElementState::Pressed,
            true,
        ));
        // Escape goes through the normal tree-first key path, not system-back.
        assert!(!is_system_back_key(
            &WinitKey::Named(NamedKey::Escape),
            PhysicalKey::Code(KeyCode::Escape),
            ElementState::Pressed,
            false,
        ));
    }

    #[test]
    fn post_layout_schedules_redraw_when_post_build_flips_selection() {
        let mut tree = ViewTree::new(View::new().key("root")).expect("tree");
        let mut interaction = lumina::InteractionContext::new();
        let mut on_complete = None;
        let mut after_layout: Vec<Box<dyn FnMut(&mut ViewTree)>> = Vec::new();

        // Drain any leftover thread-local hooks from sibling tests first.
        crate::run_post_build(&mut interaction);
        interaction.clear_state_changed();

        // Steady frame with no pending post_build stays idle.
        assert!(!run_post_layout(
            &mut tree,
            &mut interaction,
            1.0 / 60.0,
            1.0,
            &mut on_complete,
            &mut after_layout,
        ));

        // Simulate a toggle newly mounted inside an overlay registering its
        // selected state during layout_frame: run_post_layout must report active
        // so the runner ticks animations instead of sleeping on the base (off) pose.
        crate::register_post_build(|ctx| {
            ctx.set_selected("overlay_toggle_knob", true);
        });
        assert!(
            run_post_layout(
                &mut tree,
                &mut interaction,
                1.0 / 60.0,
                1.0,
                &mut on_complete,
                &mut after_layout,
            ),
            "post_build selection flip must keep the frame loop awake for the animation tick"
        );

        // Once the frame renders and clears state_changed, steady frames go idle again.
        interaction.clear_state_changed();
        assert!(!run_post_layout(
            &mut tree,
            &mut interaction,
            1.0 / 60.0,
            1.0,
            &mut on_complete,
            &mut after_layout,
        ));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn signal_sender_updates_signals_from_worker_threads_including_non_partial_eq_and_cleans_up() {
        #[derive(Clone, Debug)]
        struct NonEqPayload {
            tag: String,
        }

        let (tx_chan, rx_chan) = std::sync::mpsc::channel();
        let main_sender = MainThreadSender {
            tx: tx_chan,
            proxy: None,
        };

        let text_sig = Signal::new("initial".to_string());
        let non_eq_sig = Signal::new(NonEqPayload {
            tag: "before".into(),
        });
        let count_sig = Signal::new(10_i32);

        let text_runs = Rc::new(Cell::new(0));
        let _eff = lumina::Effect::new({
            let text_sig = text_sig.clone();
            let text_runs = Rc::clone(&text_runs);
            move || {
                let _ = text_sig.get();
                text_runs.set(text_runs.get() + 1);
            }
        });
        assert_eq!(text_runs.get(), 1);

        let text_tx = main_sender.bind(&text_sig);
        let non_eq_tx = main_sender.bind(&non_eq_sig);
        let count_tx = main_sender.bind(&count_sig);
        assert_eq!(signal_slot_count(), 3);

        // Move SignalSenders into a real worker thread and drop them on exit.
        let handle = std::thread::spawn(move || {
            text_tx.set("from-worker".to_string());
            non_eq_tx.set_unchecked(NonEqPayload {
                tag: "after".into(),
            });
            count_tx.mutate(|n| {
                *n += 5;
                true
            });
        });
        handle.join().expect("worker thread completes");

        // Drain the main-thread channel just as `AppRunner` / `HeadlessSession` does.
        while let Ok(f) = rx_chan.try_recv() {
            f();
        }

        assert_eq!(text_sig.get_untracked(), "from-worker");
        assert_eq!(text_runs.get(), 2);
        assert_eq!(non_eq_sig.with_untracked(|p| p.tag.clone()), "after");
        assert_eq!(count_sig.get_untracked(), 15);
        // All three worker handles dropped -> slot leases cleaned up with zero leaks.
        assert_eq!(signal_slot_count(), 0);
    }

    #[test]
    fn transparent_builder_and_clear_color_preserve_alpha() {
        let builder = AppBuilder::new("Transparent").transparent(true);
        assert!(builder.transparent);
        assert!(builder.renderer_config.transparent);

        // No explicit background: opaque uses theme alpha 1.0, transparent clears to TRANSPARENT.
        let opaque_default = resolve_clear_color(None, false);
        assert_eq!(opaque_default.a, 1.0);
        assert_eq!(resolve_clear_color(None, true), wgpu::Color::TRANSPARENT);

        // Explicit translucent background: alpha preserved only when transparent.
        let tint = lumina::Color::srgba(0.2, 0.4, 0.6, 0.5);
        let static_bg = BackgroundSource::Static(tint);
        assert_eq!(resolve_clear_color(Some(&static_bg), false).a, 1.0);
        assert!((resolve_clear_color(Some(&static_bg), true).a - 0.5).abs() < 1e-6);

        let reactive = Signal::new(tint);
        let reactive_bg = BackgroundSource::Reactive(reactive);
        assert_eq!(resolve_clear_color(Some(&reactive_bg), false).a, 1.0);
        assert!((resolve_clear_color(Some(&reactive_bg), true).a - 0.5).abs() < 1e-6);
    }

    #[test]
    fn borderless_and_window_attributes_configure_window() {
        let builder = AppBuilder::new("Floating HUD")
            .decorations(false)
            .transparent(true)
            .window_attributes(|attrs| {
                attrs.with_window_level(winit::window::WindowLevel::AlwaysOnTop)
            });
        assert!(!builder.decorations);
        assert!(builder.transparent);
        assert_eq!(builder.window_attributes_fns.len(), 1);

        let base = Window::default_attributes()
            .with_decorations(builder.decorations)
            .with_transparent(builder.transparent);
        let configured = builder
            .window_attributes_fns
            .iter()
            .fold(base, |acc, f| f(acc));
        assert!(!configured.decorations);
        assert!(configured.transparent);
        assert_eq!(
            configured.window_level,
            winit::window::WindowLevel::AlwaysOnTop
        );

        // Safe no-ops when no live OS window is active on this thread.
        #[cfg(not(target_arch = "wasm32"))]
        {
            drag_window();
            set_window_decorations(false);
        }
    }

    #[test]
    fn macos_chrome_builders_configure_primary_and_secondary_windows() {
        let builder = AppBuilder::new("macOS Chrome")
            .unified_titlebar()
            .traffic_light_inset(14.0, 14.0)
            .macos_vibrancy(lumina::MacosVibrancyMaterial::Sidebar);
        assert_eq!(builder.transparent, cfg!(target_os = "macos"));
        assert_eq!(
            builder.renderer_config.transparent,
            cfg!(target_os = "macos")
        );
        let chrome = builder.macos_chrome.as_ref().expect("macos_chrome set");
        let titlebar = chrome.titlebar.as_ref().expect("titlebar set");
        assert!(titlebar.full_size_content);
        assert!(titlebar.transparent_titlebar);
        assert!(titlebar.hide_title);
        assert_eq!(titlebar.traffic_light_inset, Some([14.0, 14.0]));
        assert_eq!(
            chrome.vibrancy.map(|v| v.material),
            Some(lumina::MacosVibrancyMaterial::Sidebar)
        );

        // Calling unified_titlebar() after traffic_light_inset() preserves the inset.
        let preserved = AppBuilder::new("Preserved")
            .traffic_light_inset(16.0, 15.0)
            .unified_titlebar();
        assert_eq!(
            preserved
                .macos_chrome
                .as_ref()
                .and_then(|c| c.titlebar.as_ref())
                .and_then(|t| t.traffic_light_inset),
            Some([16.0, 15.0])
        );

        let spec = WindowSpec::new("HUD")
            .unified_titlebar()
            .traffic_light_inset(12.0, 12.0)
            .macos_vibrancy(lumina::MacosVibrancyMaterial::HudWindow);
        assert_eq!(spec.transparent, cfg!(target_os = "macos"));
        assert_eq!(spec.renderer_config.transparent, cfg!(target_os = "macos"));
        assert_eq!(
            spec.macos_chrome
                .as_ref()
                .and_then(|c| c.vibrancy)
                .map(|v| v.material),
            Some(lumina::MacosVibrancyMaterial::HudWindow)
        );

        // Explicit `.transparent(true)` is preserved across platforms even when
        // combined with `macos_chrome` / `macos_vibrancy`.
        let explicit_primary = AppBuilder::new("Explicit").transparent(true).macos_chrome(
            lumina::MacosWindowChrome::new().with_vibrancy(lumina::MacosVibrancy::new(
                lumina::MacosVibrancyMaterial::Popover,
            )),
        );
        assert!(explicit_primary.transparent);
        assert!(explicit_primary.renderer_config.transparent);

        let explicit_secondary = WindowSpec::new("Explicit HUD")
            .transparent(true)
            .macos_vibrancy(lumina::MacosVibrancyMaterial::Popover);
        assert!(explicit_secondary.transparent);
        assert!(explicit_secondary.renderer_config.transparent);
    }

    #[test]
    fn compute_titlebar_clearance_handles_chrome_decorations_fullscreen_and_platform() {
        let unified_default =
            lumina::MacosWindowChrome::new().with_titlebar(lumina::MacosTitlebarStyle::unified());
        let unified_custom = lumina::MacosWindowChrome::new().with_titlebar(
            lumina::MacosTitlebarStyle::unified().with_traffic_light_inset(18.0, 16.0),
        );
        let non_fullsize = lumina::MacosWindowChrome::new()
            .with_titlebar(lumina::MacosTitlebarStyle::default().with_transparent_titlebar(true));
        let negative_inset = lumina::MacosWindowChrome::new().with_titlebar(
            lumina::MacosTitlebarStyle::unified().with_traffic_light_inset(-8.0, 14.0),
        );
        let nan_inset = lumina::MacosWindowChrome::new().with_titlebar(
            lumina::MacosTitlebarStyle::unified().with_traffic_light_inset(f64::NAN, 14.0),
        );

        // macOS formula checks (run on every host OS so the geometry never rots).
        assert_eq!(compute_macos_titlebar_clearance(None, true, false), 0.0);
        assert_eq!(
            compute_macos_titlebar_clearance(Some(&non_fullsize), true, false),
            0.0
        );
        assert_eq!(
            compute_macos_titlebar_clearance(Some(&unified_default), true, false),
            78.0
        );
        assert_eq!(
            compute_macos_titlebar_clearance(Some(&unified_custom), true, false),
            82.0
        );
        assert_eq!(
            compute_macos_titlebar_clearance(Some(&unified_custom), false, false),
            0.0
        );
        assert_eq!(
            compute_macos_titlebar_clearance(Some(&unified_custom), true, true),
            0.0
        );
        assert_eq!(
            compute_macos_titlebar_clearance(Some(&negative_inset), true, false),
            64.0
        );
        assert_eq!(
            compute_macos_titlebar_clearance(Some(&nan_inset), true, false),
            78.0
        );

        // Platform wrapper returns the macOS clearance on macOS and 0.0 elsewhere.
        let expected = if cfg!(target_os = "macos") { 82.0 } else { 0.0 };
        assert_eq!(
            compute_titlebar_clearance(Some(&unified_custom), true, false),
            expected
        );
    }

    #[test]
    fn color_gamut_display_p3_switches_blend_space_to_linear() {
        let builder = AppBuilder::new("WideGamut")
            .color_gamut(lumina::ColorGamut::DisplayP3)
            .build(|_cx| View::new());
        assert_eq!(
            builder.renderer_config.color_gamut,
            lumina::ColorGamut::DisplayP3
        );
        assert_eq!(
            builder.renderer_config.blend_space,
            lumina::BlendSpace::Linear
        );
    }

    #[test]
    fn action_registry_shortcut_display_and_tooltip_helpers() {
        let reg = ActionRegistry::new();
        let toggle = ActionId("view.toggle_theme");
        let unbound = ActionId("view.unbound");

        reg.register(
            ActionSpec::new(toggle, "Toggle Theme")
                .category("View")
                .default_shortcut(Shortcut::new(lumina::Modifier::Primary, Key::D)),
        );
        reg.register(ActionSpec::new(unbound, "Unbound Action").category("View"));

        let expected_sc = Shortcut::new(lumina::Modifier::Primary, Key::D).display();
        assert_eq!(
            reg.shortcut_display(toggle).as_deref(),
            Some(expected_sc.as_str())
        );
        assert_eq!(
            reg.tooltip_with_shortcut("Toggle Theme", toggle),
            format!("Toggle Theme ({expected_sc})")
        );
        assert_eq!(reg.shortcut_display(unbound), None);
        assert_eq!(
            reg.tooltip_with_shortcut("Unbound Action", unbound),
            "Unbound Action"
        );
        assert_eq!(
            reg.tooltip_with_shortcut("Missing", ActionId("missing")),
            "Missing"
        );
    }

    #[test]
    fn dispatch_app_key_core_bubbles_command_chords_from_text_and_number_inputs() {
        use crate::widgets::{NumberInputState, TextFieldState, number_input, text_input};
        use lumina::{InteractionContext, KeyEvent, Modifiers, Style};

        let text_state = TextFieldState::new("hello");
        let num_state = NumberInputState::new(42.0);
        let root = View::new()
            .style(Style::new().column().width(320.0).height(160.0))
            .children(vec![
                text_input(&text_state).key("ti").build(),
                number_input(&num_state).key("ni").build(),
            ]);

        let mut tree = ViewTree::new(root).expect("tree");
        let mut interaction = InteractionContext::new();
        tree.compute_layout(320.0, 160.0).expect("layout");

        let actions = ActionRegistry::new();
        let cmd_d_action = ActionId("test.cmd_d");
        actions.register(
            ActionSpec::new(cmd_d_action, "Toggle Theme")
                .category("View")
                .default_shortcut(Shortcut::new(lumina::Modifier::Primary, Key::D)),
        );

        let cmd_d_count = Rc::new(Cell::new(0u32));
        let f5_count = Rc::new(Cell::new(0u32));
        let plain_d_count = Rc::new(Cell::new(0u32));
        let cmd_a_count = Rc::new(Cell::new(0u32));

        let mut shortcuts = vec![
            ShortcutEntry {
                action_id: Some(cmd_d_action),
                shortcut: Shortcut::new(lumina::Modifier::Primary, Key::D),
                name: "Toggle Theme".into(),
                handler: Box::new({
                    let c = Rc::clone(&cmd_d_count);
                    move || c.set(c.get() + 1)
                }),
                global: false,
            },
            ShortcutEntry {
                action_id: None,
                shortcut: Shortcut::key_only(Key::F5),
                name: "Refresh".into(),
                handler: Box::new({
                    let c = Rc::clone(&f5_count);
                    move || c.set(c.get() + 1)
                }),
                global: false,
            },
            ShortcutEntry {
                action_id: None,
                shortcut: Shortcut::key_only(Key::D),
                name: "Plain D".into(),
                handler: Box::new({
                    let c = Rc::clone(&plain_d_count);
                    move || c.set(c.get() + 1)
                }),
                global: false,
            },
            ShortcutEntry {
                action_id: None,
                shortcut: Shortcut::new(lumina::Modifier::Primary, Key::A),
                name: "App Select All".into(),
                handler: Box::new({
                    let c = Rc::clone(&cmd_a_count);
                    move || c.set(c.get() + 1)
                }),
                global: false,
            },
        ];

        let primary_mods = if lumina::platform::mac_keyboard_conventions() {
            Modifiers {
                meta: true,
                ..Default::default()
            }
        } else {
            Modifiers {
                ctrl: true,
                ..Default::default()
            }
        };

        for focus_key in ["ti", "ni"] {
            interaction.set_focused(Some(std::borrow::Cow::Borrowed(focus_key)));
            assert!(
                tree.focused_view_wants_ime(&interaction),
                "{focus_key} must want IME"
            );

            // 1. Plain key while typing is suppressed (not a command chord).
            let consumed_plain = tree.handle_key_event(
                &mut interaction,
                KeyEvent::Down {
                    key: Key::D,
                    modifiers: Modifiers::default(),
                },
            );
            dispatch_app_key_core(
                &mut [],
                &mut [],
                &mut shortcuts,
                &actions,
                #[cfg(feature = "overlays")]
                &[],
                Some(&mut tree),
                Some(&interaction),
                Key::D,
                true,
                Modifiers::default(),
                consumed_plain,
            );
            assert_eq!(
                plain_d_count.get(),
                0,
                "plain D must stay suppressed in {focus_key}"
            );

            // 2. Unhandled Cmd/Ctrl+D bubbles to app shortcuts.
            let consumed_cmd_d = tree.handle_key_event(
                &mut interaction,
                KeyEvent::Down {
                    key: Key::D,
                    modifiers: primary_mods,
                },
            );
            assert!(
                !consumed_cmd_d,
                "{focus_key} must propagate unhandled Primary+D"
            );
            let before_d = cmd_d_count.get();
            dispatch_app_key_core(
                &mut [],
                &mut [],
                &mut shortcuts,
                &actions,
                #[cfg(feature = "overlays")]
                &[],
                Some(&mut tree),
                Some(&interaction),
                Key::D,
                true,
                primary_mods,
                consumed_cmd_d,
            );
            assert_eq!(
                cmd_d_count.get(),
                before_d + 1,
                "Primary+D must bubble from {focus_key} to ActionRegistry shortcut"
            );

            // 3. F5 function-key chord bubbles from IME-focused field.
            let consumed_f5 = tree.handle_key_event(
                &mut interaction,
                KeyEvent::Down {
                    key: Key::F5,
                    modifiers: Modifiers::default(),
                },
            );
            assert!(!consumed_f5);
            let before_f5 = f5_count.get();
            dispatch_app_key_core(
                &mut [],
                &mut [],
                &mut shortcuts,
                &actions,
                #[cfg(feature = "overlays")]
                &[],
                Some(&mut tree),
                Some(&interaction),
                Key::F5,
                true,
                Modifiers::default(),
                consumed_f5,
            );
            assert_eq!(f5_count.get(), before_f5 + 1);

            // 4. Primary+A is consumed by the field and does NOT fire app shortcut.
            let consumed_cmd_a = tree.handle_key_event(
                &mut interaction,
                KeyEvent::Down {
                    key: Key::A,
                    modifiers: primary_mods,
                },
            );
            assert!(consumed_cmd_a, "{focus_key} must consume Primary+A");
            dispatch_app_key_core(
                &mut [],
                &mut [],
                &mut shortcuts,
                &actions,
                #[cfg(feature = "overlays")]
                &[],
                Some(&mut tree),
                Some(&interaction),
                Key::A,
                true,
                primary_mods,
                consumed_cmd_a,
            );
            assert_eq!(
                cmd_a_count.get(),
                0,
                "consumed Primary+A must not bubble from {focus_key}"
            );
        }
    }
}

#[cfg(test)]
mod multi_window_tests {
    use super::*;
    use crate::window_scope::{WindowAmbient, enter_ambient};

    #[test]
    fn window_id_primary_and_monotonic_allocation() {
        assert!(WindowId::PRIMARY.is_primary());
        assert_eq!(WindowId::PRIMARY.raw(), 0);
        assert_eq!(WindowId::PRIMARY.to_string(), "primary");

        let mgr = WindowManager::new();
        let a = mgr.alloc_id();
        let b = mgr.alloc_id();
        assert!(!a.is_primary());
        assert!(!b.is_primary());
        assert_ne!(a, b);
        assert!(a < b);
        assert_eq!(a.to_string(), format!("window-{}", a.raw()));
    }

    #[test]
    fn window_spec_configures_attributes_and_close_policy() {
        let spec = WindowSpec::new("Live Inspector")
            .size(420, 520)
            .min_size(320, 360)
            .max_size(900, 1200)
            .position(748, 100)
            .resizable(false)
            .decorations(false)
            .transparent(true)
            .color_gamut(lumina::ColorGamut::DisplayP3)
            .scroll(true);

        assert_eq!(spec.title(), "Live Inspector");
        assert_eq!(spec.configured_size(), (420, 520));
        assert_eq!(spec.configured_position(), Some((748, 100)));
        assert!(spec.transparent);
        assert!(spec.renderer_config.transparent);
        assert_eq!(
            spec.renderer_config.color_gamut,
            lumina::ColorGamut::DisplayP3
        );
        assert_eq!(spec.renderer_config.blend_space, lumina::BlendSpace::Linear);

        let attrs = spec.to_window_attributes();
        assert_eq!(attrs.title, "Live Inspector");
        assert!(!attrs.resizable);
        assert!(!attrs.decorations);
        assert!(attrs.transparent);
        assert!(attrs.min_inner_size.is_some());
        assert!(attrs.max_inner_size.is_some());
        assert!(attrs.position.is_some());

        let builder = crate::app("Primary")
            .size(640, 520)
            .max_size(1400, 1000)
            .position(80, 100)
            .close_policy(ClosePolicy::ExitWhenAllClosed)
            .with_window(spec, |_cx| View::new())
            .build(|_cx| View::new());

        assert_eq!(builder.close_policy, ClosePolicy::ExitWhenAllClosed);
        assert_eq!(builder.position, Some((80, 100)));
        assert_eq!(builder.max_width, Some(1400));
        assert_eq!(builder.max_height, Some(1000));
        assert_eq!(builder.initial_windows.len(), 1);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn window_spec_on_close_veto_works() {
        let locked = Signal::new(true);
        let lock_clone = locked.clone();
        let mut spec = WindowSpec::new("Guarded").on_close(move || !lock_clone.get_untracked());

        assert!(!close_allowed(&mut spec.close_fn));
        locked.set(false);
        assert!(close_allowed(&mut spec.close_fn));
    }

    #[test]
    fn window_manager_tracks_open_windows_and_titles_reactively() {
        let mgr = WindowManager::new();
        let observed_count = Rc::new(Cell::new(0usize));
        let observed_runs = Rc::new(Cell::new(0u32));

        let _eff = Effect::new({
            let mgr = mgr.clone();
            let observed_count = Rc::clone(&observed_count);
            let observed_runs = Rc::clone(&observed_runs);
            move || {
                let ids = mgr.open_window_ids();
                for id in &ids {
                    let _ = mgr.window_title(*id);
                }
                observed_count.set(ids.len());
                observed_runs.set(observed_runs.get() + 1);
            }
        });
        assert_eq!(observed_count.get(), 0);
        assert_eq!(observed_runs.get(), 1);

        mgr.mark_opened(WindowId::PRIMARY, "Workspace".to_string());
        assert!(mgr.is_window_open(WindowId::PRIMARY));
        assert_eq!(
            mgr.window_title(WindowId::PRIMARY).as_deref(),
            Some("Workspace")
        );
        assert_eq!(observed_count.get(), 1);

        let sec_id = mgr.open_window(WindowSpec::new("Inspector"), |_cx| View::new());
        // Command is queued for the runner; window is not open until materialized.
        assert!(!mgr.is_window_open(sec_id));
        let cmds = mgr.drain_commands();
        assert_eq!(cmds.len(), 1);

        mgr.mark_opened(sec_id, "Inspector".to_string());
        assert!(mgr.is_window_open(sec_id));
        assert_eq!(mgr.open_window_ids(), vec![WindowId::PRIMARY, sec_id]);
        assert_eq!(observed_count.get(), 2);

        let runs_before_retitle = observed_runs.get();
        mgr.set_window_title(sec_id, "Inspector (Edited)");
        assert_eq!(
            mgr.window_title(sec_id).as_deref(),
            Some("Inspector (Edited)")
        );
        assert!(observed_runs.get() > runs_before_retitle);

        mgr.close_window(sec_id);
        mgr.focus_window(WindowId::PRIMARY);
        let follow_up = mgr.drain_commands();
        assert_eq!(follow_up.len(), 3); // SetTitle, Close, Focus

        mgr.mark_closed(sec_id);
        assert!(!mgr.is_window_open(sec_id));
        assert_eq!(mgr.open_window_ids(), vec![WindowId::PRIMARY]);
        assert_eq!(mgr.window_title(sec_id), None);
        assert_eq!(observed_count.get(), 1);
    }

    #[test]
    fn per_window_viewport_width_class_and_safe_area_are_isolated() {
        let amb_a = Rc::new(WindowAmbient::new());
        let amb_b = Rc::new(WindowAmbient::new());

        let runs_a = Rc::new(Cell::new(0u32));
        let runs_b = Rc::new(Cell::new(0u32));
        let class_a = Rc::new(Cell::new(crate::SizeClass::Regular));
        let class_b = Rc::new(Cell::new(crate::SizeClass::Regular));

        let _eff_a = {
            let _g = enter_ambient(&amb_a);
            let amb = Rc::clone(&amb_a);
            let runs = Rc::clone(&runs_a);
            let cls = Rc::clone(&class_a);
            Effect::new(move || {
                let _g = enter_ambient(&amb);
                let _ = crate::viewport().get();
                let _ = crate::safe_area_insets();
                let _ = crate::titlebar_clearance();
                cls.set(crate::width_class());
                runs.set(runs.get() + 1);
            })
        };

        let _eff_b = {
            let _g = enter_ambient(&amb_b);
            let amb = Rc::clone(&amb_b);
            let runs = Rc::clone(&runs_b);
            let cls = Rc::clone(&class_b);
            Effect::new(move || {
                let _g = enter_ambient(&amb);
                let _ = crate::viewport().get();
                let _ = crate::safe_area_insets();
                let _ = crate::titlebar_clearance();
                cls.set(crate::width_class());
                runs.set(runs.get() + 1);
            })
        };

        assert_eq!(runs_a.get(), 1);
        assert_eq!(runs_b.get(), 1);

        // Resize Window A to Expanded (1280x800): only Window A's Effect fires.
        {
            let _g = enter_ambient(&amb_a);
            crate::viewport().set(crate::Viewport {
                width: 1280.0,
                height: 800.0,
            });
        }
        assert_eq!(runs_a.get(), 2);
        assert_eq!(
            runs_b.get(),
            1,
            "resizing Window A must not rebuild Window B"
        );
        assert_eq!(class_a.get(), crate::SizeClass::Expanded);
        assert_eq!(class_b.get(), crate::SizeClass::Regular);

        // Resize Window B to Compact (420x520) and change its safe area: only B fires.
        {
            let _g = enter_ambient(&amb_b);
            crate::viewport().set(crate::Viewport {
                width: 420.0,
                height: 520.0,
            });
            crate::set_safe_area_insets(lumina::api::SafeAreaInsets {
                top: 24.0,
                bottom: 0.0,
                left: 0.0,
                right: 0.0,
            });
        }
        assert_eq!(
            runs_a.get(),
            2,
            "resizing Window B must not rebuild Window A"
        );
        assert_eq!(runs_b.get(), 3);
        assert_eq!(class_a.get(), crate::SizeClass::Expanded);
        assert_eq!(class_b.get(), crate::SizeClass::Compact);

        // Changing Window A's titlebar clearance rebuilds only Window A.
        {
            let _g = enter_ambient(&amb_a);
            crate::set_titlebar_clearance(78.0);
        }
        assert_eq!(runs_a.get(), 3);
        assert_eq!(
            runs_b.get(),
            3,
            "changing Window A titlebar clearance must not rebuild Window B"
        );
    }

    #[test]
    fn shared_signal_notifies_both_windows_with_isolated_component_registries_and_clean_teardown() {
        let amb_a = Rc::new(WindowAmbient::new());
        let amb_b = Rc::new(WindowAmbient::new());

        let wakes_a = Rc::new(Cell::new(0u32));
        let wakes_b = Rc::new(Cell::new(0u32));
        let runs_a = Rc::new(Cell::new(0u32));
        let runs_b = Rc::new(Cell::new(0u32));
        let shared = Signal::new(1i32);

        // Install distinct redraw requesters per window.
        {
            let _g = enter_ambient(&amb_a);
            let w = Rc::clone(&wakes_a);
            crate::component::set_redraw_requester(Rc::new(move || w.set(w.get() + 1)));
        }
        {
            let _g = enter_ambient(&amb_b);
            let w = Rc::clone(&wakes_b);
            crate::component::set_redraw_requester(Rc::new(move || w.set(w.get() + 1)));
        }

        // Both windows register a component with the SAME key ("counter-badge")
        // reading the same shared Signal.
        let mut tree_a = {
            let _g = enter_ambient(&amb_a);
            let view = crate::component("counter-badge", {
                let shared = shared.clone();
                let runs = Rc::clone(&runs_a);
                move || {
                    let val = shared.get();
                    runs.set(runs.get() + 1);
                    View::new().text(format!("A:{val}"))
                }
            });
            let tree = ViewTree::new(view).expect("tree_a");
            crate::sync_components(&tree);
            tree
        };
        assert!(tree_a.id_for_key("counter-badge").is_some());
        let mut tree_b = {
            let _g = enter_ambient(&amb_b);
            let view = crate::component("counter-badge", {
                let shared = shared.clone();
                let runs = Rc::clone(&runs_b);
                move || {
                    let val = shared.get();
                    runs.set(runs.get() + 1);
                    View::new().text(format!("B:{val}"))
                }
            });
            let tree = ViewTree::new(view).expect("tree_b");
            crate::sync_components(&tree);
            tree
        };

        assert_eq!(runs_a.get(), 1);
        assert_eq!(runs_b.get(), 1);

        // Syncing Window A against an empty tree must NOT evict Window B's component!
        {
            let _g = enter_ambient(&amb_a);
            let empty = ViewTree::new(View::new()).expect("empty");
            crate::sync_components(&empty);
            // Re-mount Window A's component so both stay live for the cross-window test.
            let view = crate::component("counter-badge", {
                let shared = shared.clone();
                let runs = Rc::clone(&runs_a);
                move || {
                    let val = shared.get();
                    runs.set(runs.get() + 1);
                    View::new().text(format!("A:{val}"))
                }
            });
            tree_a = ViewTree::new(view).expect("tree_a");
            crate::sync_components(&tree_a);
        }

        // Writing the shared Signal from Window B wakes BOTH Window A and Window B
        // and runs each component inside its own ambient!
        let runs_a_before = runs_a.get();
        let runs_b_before = runs_b.get();
        {
            let _g = enter_ambient(&amb_b);
            shared.set(2);
        }
        assert_eq!(runs_a.get(), runs_a_before + 1);
        assert_eq!(runs_b.get(), runs_b_before + 1);
        assert_eq!(wakes_a.get(), 1, "Window A redraw requester must fire");
        assert_eq!(wakes_b.get(), 1, "Window B redraw requester must fire");

        // Partial updates patch cleanly into each window's own tree.
        {
            let _g = enter_ambient(&amb_a);
            assert_eq!(crate::process_partial_updates(&mut tree_a, |_, _| {}), 1);
        }
        {
            let _g = enter_ambient(&amb_b);
            assert_eq!(crate::process_partial_updates(&mut tree_b, |_, _| {}), 1);
        }

        // Teardown Window B: its component Effect drops and stops firing on future writes.
        amb_b.clear();
        let runs_a_before = runs_a.get();
        let runs_b_before = runs_b.get();
        {
            let _g = enter_ambient(&amb_a);
            shared.set(3);
        }
        assert_eq!(runs_a.get(), runs_a_before + 1);
        assert_eq!(
            runs_b.get(),
            runs_b_before,
            "closed Window B component must not fire after teardown"
        );
        assert_eq!(wakes_b.get(), 1);
    }

    #[test]
    fn scroll_registry_and_build_caches_are_isolated_per_window() {
        let amb_a = Rc::new(WindowAmbient::new());
        let amb_b = Rc::new(WindowAmbient::new());

        let sig_a = {
            let _g = enter_ambient(&amb_a);
            register_root_scroller(true).expect("root scroller a")
        };
        let _sig_b = {
            let _g = enter_ambient(&amb_b);
            register_root_scroller(true).expect("root scroller b")
        };

        // Window A and Window B both use key "app-scroll-viewport" without colliding.
        {
            let _g = enter_ambient(&amb_a);
            let mut s = sig_a.get_untracked();
            s.set_vertical_bounds(1000.0, 400.0);
            s.scroll_to(120.0, false);
            sig_a.set(s);
            assert_eq!(
                crate::scroll_container_signal("app-scroll-viewport")
                    .expect("a")
                    .get_untracked()
                    .offset(),
                120.0
            );
            // Evicting scroll containers in Window A must not touch Window B.
            crate::scroll_registry::sync_with_tree(|_| false);
            assert!(crate::scroll_container_signal("app-scroll-viewport").is_none());
        }
        {
            let _g = enter_ambient(&amb_b);
            assert_eq!(
                crate::scroll_container_signal("app-scroll-viewport")
                    .expect("Window B scroll container must survive Window A sync")
                    .get_untracked()
                    .offset(),
                0.0
            );
        }

        // Uncontrolled widget cache in Window B survives GC sweeps (`reset_build_ids`) in Window A.
        let b_cached = {
            let _g = enter_ambient(&amb_b);
            let s = crate::widgets::cached_uncontrolled_f32("split-0", 0.35);
            s.set(0.65);
            s
        };
        {
            let _g = enter_ambient(&amb_a);
            // Two full GC cycles in Window A would evict untouched entries if shared.
            crate::reset_build_ids();
            crate::reset_build_ids();
        }
        {
            let _g = enter_ambient(&amb_b);
            let again = crate::widgets::cached_uncontrolled_f32("split-0", 0.35);
            assert!(
                (again.get_untracked() - 0.65).abs() < 1e-6,
                "Window B uncontrolled cache must not be evicted by Window A rebuilds"
            );
            assert_eq!(again.id(), b_cached.id());
        }
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn overlays_remain_isolated_between_two_window_trees() {
        struct FixedMeasurer;
        impl lumina::layout::TextMeasurer for FixedMeasurer {
            fn measure_text(
                &mut self,
                text: &str,
                font_size: f32,
                line_height: f32,
                _max_width: Option<f32>,
                _font_weight: Option<u16>,
                _font_family: Option<&str>,
            ) -> (f32, f32) {
                (text.len() as f32 * font_size * 0.6, line_height)
            }
        }

        let open_a = Signal::new(true);
        let open_b = Signal::new(false);

        let build_tree = |open: &Signal<bool>, title: &'static str| {
            let root = crate::Modal::new(open)
                .content(move || crate::label(title).build())
                .trigger(
                    View::new()
                        .key("trigger")
                        .style(lumina::Style::new().size(100.0, 40.0)),
                )
                .build();
            let mut tree = ViewTree::new(root).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            tree
        };

        let mut tree_a = build_tree(&open_a, "Modal A");
        let mut tree_b = build_tree(&open_b, "Modal B");
        let mut ctx_a = lumina::InteractionContext::new();
        let mut ctx_b = lumina::InteractionContext::new();
        let mut measurer = FixedMeasurer;

        ctx_a
            .layout_frame(&mut tree_a, 600.0, 400.0, 0.0, &mut measurer)
            .expect("layout a");
        ctx_b
            .layout_frame(&mut tree_b, 400.0, 400.0, 0.0, &mut measurer)
            .expect("layout b");

        assert_eq!(
            tree_a.overlays().count(),
            1,
            "Window A modal should be open"
        );
        assert_eq!(tree_b.overlays().count(), 0, "Window B must have no modal");

        open_b.set(true);
        ctx_b
            .layout_frame(&mut tree_b, 400.0, 400.0, 0.0, &mut measurer)
            .expect("layout b 2");
        assert_eq!(tree_a.overlays().count(), 1);
        assert_eq!(tree_b.overlays().count(), 1);

        // Dismissing Window A's modal via back dispatch does not affect Window B.
        assert!(crate::dispatch_back(&mut tree_a));
        assert!(!open_a.get_untracked());
        assert!(open_b.get_untracked());
    }

    #[test]
    fn parse_devtools_window_id_round_trips_display_format() {
        assert_eq!(parse_devtools_window_id("primary"), Some(WindowId::PRIMARY));
        assert_eq!(
            parse_devtools_window_id(&WindowId::PRIMARY.to_string()),
            Some(WindowId::PRIMARY)
        );
        let secondary = WindowId::from_raw(3);
        assert_eq!(
            parse_devtools_window_id(&secondary.to_string()),
            Some(secondary)
        );
        assert_eq!(parse_devtools_window_id("window-0"), None);
        assert_eq!(parse_devtools_window_id("window-abc"), None);
        assert_eq!(parse_devtools_window_id(""), None);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn primary_ambient_clear_drops_components_and_width_class_before_tls_exit() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let cleanup_runs = Arc::new(AtomicUsize::new(0));
        let cleanup_runs_thread = Arc::clone(&cleanup_runs);

        // Spawn a fresh thread mirroring `AppBuilder::run`: `default_ambient()`
        // is initialized *before* reactive TLS keys (`CURRENT_OWNER`,
        // `ACTIVE_SOURCES`), so without `WindowAmbient::clear()` tearing down
        // components and `width_class`, `DEFAULT_AMBIENT` would drop them
        // during TLS destruction after reactive TLS keys are already gone.
        let handle = std::thread::spawn(move || {
            let primary = crate::window_scope::default_ambient();
            let sig = Signal::new(1_i32);

            let _view = crate::component("primary-panel", {
                let sig = sig.clone();
                let runs = Arc::clone(&cleanup_runs_thread);
                move || {
                    let _ = sig.get();
                    let _ = crate::width_class();
                    let r = Arc::clone(&runs);
                    lumina::on_cleanup(move || {
                        r.fetch_add(1, Ordering::SeqCst);
                    });
                    View::new()
                }
            });

            assert_eq!(crate::component::live_count(), 1);
            assert!(primary.width_class.borrow().is_some());

            primary.clear();

            assert_eq!(crate::component::live_count(), 0);
            assert!(primary.width_class.borrow().is_none());
            assert_eq!(
                cleanup_runs_thread.load(Ordering::SeqCst),
                1,
                "component cleanup must run eagerly during WindowAmbient::clear"
            );
        });

        handle
            .join()
            .expect("thread must exit cleanly without TLS AccessError");
        assert_eq!(cleanup_runs.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn dispatch_action_invokes_registered_handler_even_without_shortcut() {
        let ran = Rc::new(Cell::new(0u32));
        let ran_cb = Rc::clone(&ran);
        let id = ActionId("test.run_from_palette");

        let mut shortcuts = vec![ShortcutEntry {
            action_id: Some(id),
            shortcut: Shortcut::key_only(Key::F12),
            name: "Run From Palette".to_string(),
            handler: Box::new(move || ran_cb.set(ran_cb.get() + 1)),
            global: false,
        }];

        crate::dispatch_action(id);
        assert!(dispatch_registered_actions(&mut shortcuts));
        assert_eq!(ran.get(), 1);

        // Draining again with nothing queued is a no-op.
        assert!(!dispatch_registered_actions(&mut shortcuts));
        assert_eq!(ran.get(), 1);
    }
}
