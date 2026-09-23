//! Scene module for `examples/component_os_shell.rs` and
//! `benches/component_os_shell.rs`.
//!
//! Builds the synthetic OS shell topology used as the test subject for
//! the granular-rebuild benchmark in
//! `lumina/docs/implementation_plans/AUTOMATIC_SCENE_CACHING_AND_GRANULAR_REBUILD_PLAN.md`,
//! Phase 4d. The shell mirrors the topology described in §2.2:
//!
//! ```text
//! Shell                                — parent build, reads no signals
//! ├─ Taskbar
//! │  ├─ component("taskbar.app_launcher")     — reads launcher_open
//! │  ├─ component("taskbar.workspace_switcher") — reads workspace
//! │  ├─ component("taskbar.system_tray")      — reads battery / wifi / bluetooth
//! │  └─ component("taskbar.clock")            — reads time
//! ├─ WindowArea
//! │  └─ component("window.{i}") × N           — each reads its own pos/size/title/focused
//! └─ Sidebar
//!    ├─ component("notification_center")      — reads notifications
//!    ├─ component("control_center")           — reads volume/brightness/dnd
//!    └─ component("lock_screen")              — reads lock_state
//! ```
//!
//! At `window_count = 16` this produces 23 components and ~1000 views,
//! matching the §4d target. The parent build closure deliberately reads
//! no ticking signals — every per-component signal change goes through
//! `patch_subtree` rather than re-running the parent build.

use lumina::{AlignItems, Color, ColorScheme, Overflow, Position, Radius, Signal, Style, View};

use crate::component;
use crate::layout::{hstack, label, spacer, vstack};
use crate::theme::{Space, Theme, ThemeContext};

/// Per-window reactive state. Each `Signal` is read by exactly one
/// component (the matching `component("window.{i}", ...)` callsite),
/// so updating it triggers a single isolated `patch_subtree` and never
/// touches the parent build closure.
pub struct WindowSignals {
    /// Window title shown in the title bar.
    pub title: Signal<String>,
    /// (x, y) position of the window's top-left corner.
    pub position: Signal<(f32, f32)>,
    /// (width, height) of the window.
    pub size: Signal<(f32, f32)>,
    /// Whether the window has keyboard focus (controls chrome color).
    pub focused: Signal<bool>,
}

impl WindowSignals {
    /// Builds a fresh window with deterministic placeholder values.
    /// `i` indexes the window for layout positioning and title.
    /// The 4-column grid is sized so a 16-window shell fits comfortably
    /// inside the central window area at the example's 1100×720 default.
    fn new(i: usize) -> Self {
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        Self {
            title: Signal::new(format!("Window {}", i + 1)),
            position: Signal::new((16.0 + col * 200.0, 16.0 + row * 150.0)),
            size: Signal::new((180.0, 130.0)),
            focused: Signal::new(i == 0),
        }
    }
}

/// Bundles every signal in the synthetic OS shell. Construct once, share
/// between the example (passes the state into the build closure) and the
/// benchmark (fires individual signals to drive partial updates).
///
/// Each field is read by exactly one component. Firing one signal must
/// rebuild only its owning component — that's the invariant the §4d
/// benchmark validates.
pub struct OsShellState {
    /// Number of windows in `windows`. Stored separately so the parent
    /// build can iterate without `windows.len()` allocating.
    pub window_count: usize,

    // Taskbar signals
    /// Whether the app launcher menu is open.
    pub launcher_open: Signal<bool>,
    /// Active workspace index (1..=N).
    pub workspace: Signal<u32>,
    /// Battery percentage (0..=100).
    pub battery: Signal<u8>,
    /// Wi-Fi enabled.
    pub wifi: Signal<bool>,
    /// Bluetooth enabled.
    pub bluetooth: Signal<bool>,
    /// Wall-clock seconds since the example started. Advances on a
    /// fixed interval — the canonical "ticking signal" the plan §2.2
    /// uses to motivate granular rebuild.
    pub time: Signal<f32>,

    // Window manager signals
    /// Per-window reactive state. The benchmark fires `windows[i]`
    /// signals to measure the partial-update path.
    pub windows: Vec<WindowSignals>,

    // Sidebar signals
    /// Number of unread notifications.
    pub notifications: Signal<u32>,
    /// Speaker volume (0..=100).
    pub volume: Signal<u8>,
    /// Display brightness (0..=100).
    pub brightness: Signal<u8>,
    /// Do-not-disturb enabled.
    pub dnd: Signal<bool>,
    /// Whether the lock screen is shown.
    pub lock_state: Signal<bool>,
}

impl OsShellState {
    /// Creates a fresh state with `window_count` independent windows
    /// and deterministic defaults for every other signal.
    pub fn new(window_count: usize) -> Self {
        Self {
            window_count,
            launcher_open: Signal::new(false),
            workspace: Signal::new(1),
            battery: Signal::new(82),
            wifi: Signal::new(true),
            bluetooth: Signal::new(false),
            time: Signal::new(0.0),
            windows: (0..window_count).map(WindowSignals::new).collect(),
            notifications: Signal::new(3),
            volume: Signal::new(60),
            brightness: Signal::new(75),
            dnd: Signal::new(false),
            lock_state: Signal::new(false),
        }
    }
}

/// Snapshot of theme colors used to style the shell. Read once at the
/// top of `scene` so individual `component()` build closures don't have
/// to touch the (signal-backed) theme context — that would register a
/// theme dependency on every component, defeating tracking isolation.
#[derive(Clone, Copy)]
struct ShellColors {
    background: Color,
    surface: Color,
    surface_elevated: Color,
    text: Color,
    text_secondary: Color,
    primary: Color,
    divider: Color,
    accent_dim: Color,
}

impl ShellColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let c = theme.colors();
        Self {
            background: c.background,
            surface: c.surface,
            surface_elevated: c.surface_elevated,
            text: c.text,
            text_secondary: c.text_secondary,
            primary: c.primary,
            divider: c.divider,
            accent_dim: c.primary.with_alpha(0.25),
        }
    }
}

/// Builds the OS shell view tree.
///
/// `dark` selects the ambient theme (matches the convention used by the
/// other scenes in this module). The returned `View` contains 4 + N + 3
/// `component()` callsites where N = `state.window_count` — these are
/// the granular rebuild boundaries the benchmark exercises.
pub fn scene(state: &OsShellState, dark: bool) -> View {
    ThemeContext::set_current(if dark {
        ThemeContext::from_color_scheme(ColorScheme::Dark)
    } else {
        ThemeContext::from_color_scheme(ColorScheme::Light)
    });

    let colors = ShellColors::from_theme(&*ThemeContext::current_theme());

    let taskbar = build_taskbar(state, colors);
    let window_area = build_window_area(state, colors);
    let sidebar = build_sidebar(state, colors);

    // Top-level shell layout: taskbar across the top, window area +
    // sidebar in a row beneath. The shell itself reads no signals, so
    // the parent build closure runs once at startup.
    //
    // The body hstack has `.align(AlignItems::Stretch)` because
    // lumina-ui's HStack defaults to vertical centering — and the
    // window-area's flow content is zero (all children are absolute),
    // so center-aligning it would collapse it to height 0 and push
    // its absolute children to the visual middle of the screen. With
    // Stretch the window-area takes the full hstack height and the
    // absolute children sit at their intended (col*W, row*H) offsets
    // from the top-left.
    vstack([
        taskbar,
        hstack([window_area, sidebar])
            .gap(Space::Md)
            .align(AlignItems::Stretch)
            .build()
            .with_style(|s| s.flex_grow(1.0)),
    ])
    .gap(Space::Md)
    .padding(Space::Lg)
    .build()
    .with_style(|s| {
        s.background(colors.background)
            .width_percent(100.0)
            .height_percent(100.0)
    })
}

// =============================================================================
// Taskbar (4 components)
// =============================================================================

fn build_taskbar(state: &OsShellState, colors: ShellColors) -> View {
    let app_launcher = component("taskbar.app_launcher", {
        let launcher_open = state.launcher_open.clone();
        move || {
            let open = launcher_open.get();
            taskbar_button(if open { "Apps ▾" } else { "Apps ▸" }, open, colors)
        }
    });

    let workspace_switcher = component("taskbar.workspace_switcher", {
        let workspace = state.workspace.clone();
        move || {
            let active = workspace.get();
            // Four workspace pips, one of which is active.
            let pips: Vec<View> = (1..=4)
                .map(|i| {
                    let is_active = i == active;
                    View::new().style(
                        Style::new()
                            .width(if is_active { 16.0 } else { 8.0 })
                            .height(8.0)
                            .corner_radius(Radius::Px(4.0))
                            .background(if is_active {
                                colors.primary
                            } else {
                                colors.divider
                            }),
                    )
                })
                .collect();
            hstack(pips).gap(Space::Md).build().with_style(|s| {
                s.padding_edges(
                    Space::Px(8.0),
                    Space::Px(12.0),
                    Space::Px(8.0),
                    Space::Px(12.0),
                )
                .background(colors.surface)
                .corner_radius(Radius::Px(6.0))
            })
        }
    });

    let system_tray = component("taskbar.system_tray", {
        let battery = state.battery.clone();
        let wifi = state.wifi.clone();
        let bluetooth = state.bluetooth.clone();
        move || {
            let bat = battery.get();
            let wifi_on = wifi.get();
            let bt_on = bluetooth.get();
            hstack([
                tray_indicator(if wifi_on { "Wi-Fi" } else { "—" }, wifi_on, colors),
                tray_indicator(if bt_on { "BT" } else { "—" }, bt_on, colors),
                tray_indicator(&format!("{}%", bat), bat > 20, colors),
            ])
            .gap(Space::Md)
            .build()
        }
    });

    let clock = component("taskbar.clock", {
        let time = state.time.clone();
        move || {
            let t = time.get();
            let secs = t as u32;
            let mins = secs / 60;
            let hours = (mins / 60) % 24;
            label(format!("{:02}:{:02}:{:02}", hours, mins % 60, secs % 60))
                .caption()
                .color(colors.text)
                .build()
                .with_style(|s| {
                    s.padding_edges(
                        Space::Px(6.0),
                        Space::Px(12.0),
                        Space::Px(6.0),
                        Space::Px(12.0),
                    )
                    .background(colors.surface)
                    .corner_radius(Radius::Px(6.0))
                })
        }
    });

    hstack([
        app_launcher,
        workspace_switcher,
        spacer().build(),
        system_tray,
        clock,
    ])
    .gap(Space::Md)
    .align(AlignItems::Center)
    .build()
    .with_style(|s| {
        s.padding_edges(
            Space::Px(8.0),
            Space::Px(12.0),
            Space::Px(8.0),
            Space::Px(12.0),
        )
        .background(colors.surface_elevated)
        .corner_radius(Radius::Px(8.0))
        .min_height(44.0)
    })
}

fn taskbar_button(text: &str, active: bool, colors: ShellColors) -> View {
    label(text)
        .caption()
        .color(if active { Color::WHITE } else { colors.text })
        .build()
        .with_style(|s| {
            s.padding_edges(
                Space::Px(6.0),
                Space::Px(12.0),
                Space::Px(6.0),
                Space::Px(12.0),
            )
            .background(if active {
                colors.primary
            } else {
                colors.surface
            })
            .corner_radius(Radius::Px(6.0))
        })
}

fn tray_indicator(text: &str, on: bool, colors: ShellColors) -> View {
    label(text)
        .caption()
        .color(if on {
            colors.text
        } else {
            colors.text_secondary
        })
        .build()
        .with_style(|s| {
            s.padding_edges(
                Space::Px(4.0),
                Space::Px(8.0),
                Space::Px(4.0),
                Space::Px(8.0),
            )
            .background(if on {
                colors.surface
            } else {
                Color::TRANSPARENT
            })
            .corner_radius(Radius::Px(4.0))
        })
}

// =============================================================================
// Window manager (N window components)
// =============================================================================

fn build_window_area(state: &OsShellState, colors: ShellColors) -> View {
    // The window area is a plain absolute-positioning canvas. The
    // parent build does NOT read window_count via a signal; the
    // count is captured by value in `OsShellState::new`. Adding or
    // removing windows requires recreating the state, which is
    // intentional — the §4d benchmark measures steady-state partial
    // updates, not window add/remove.
    let mut children: Vec<View> = Vec::with_capacity(state.window_count);
    for (i, w) in state.windows.iter().enumerate() {
        children.push(build_window_component(i, w, colors));
    }
    View::new()
        .style(
            Style::new()
                .position(Position::Relative)
                .flex_grow(1.0)
                .background(colors.surface)
                .corner_radius(Radius::Px(8.0))
                // Clip stray windows at the desktop edge, the way a
                // real window manager would. Safe because the parent
                // hstack is now `align: stretch`, so the window-area
                // has the full hstack height and absolute children
                // at (col×200, row×150) sit comfortably inside it.
                .overflow(Overflow::Hidden),
        )
        .children(children)
}

fn build_window_component(i: usize, w: &WindowSignals, colors: ShellColors) -> View {
    let key = format!("window.{}", i);
    let title = w.title.clone();
    let position = w.position.clone();
    let size = w.size.clone();
    let focused = w.focused.clone();

    component(key, move || {
        let (x, y) = position.get();
        let (width, height) = size.get();
        let is_focused = focused.get();
        let title_text = title.get();

        // ── Title bar (8 views) ────────────────────────────────────
        let title_bar = hstack([
            // Three traffic-light dots — close, minimize, maximize.
            // Each dot is a single view, three dots = 3 views.
            traffic_light(Color::rgb(255, 95, 86)),
            traffic_light(Color::rgb(255, 189, 46)),
            traffic_light(Color::rgb(39, 201, 63)),
            label(&title_text)
                .caption()
                .color(if is_focused {
                    colors.text
                } else {
                    colors.text_secondary
                })
                .build()
                .with_style(|s| s.flex_grow(1.0)),
            // Right-side spacer for symmetry with the dot cluster
            spacer().build(),
        ])
        .gap(Space::Md)
        .align(AlignItems::Center)
        .build()
        .with_style(|s| {
            s.padding_edges(
                Space::Px(6.0),
                Space::Px(8.0),
                Space::Px(6.0),
                Space::Px(8.0),
            )
            .background(if is_focused {
                colors.surface_elevated
            } else {
                colors.surface
            })
            .border_bottom(1.0, colors.divider)
        });

        // ── Content area: 10 placeholder rows × 4 views each = 40 views.
        // Together with the title bar (~8 views) and the wrapping
        // window frame (1 view) this puts each window at ~50 views,
        // hitting ~1000 total at window_count = 16.
        let mut content_rows: Vec<View> = Vec::with_capacity(10);
        for row in 0..10 {
            content_rows.push(window_content_row(row, colors));
        }
        let content = vstack(content_rows)
            .gap(Space::Sm)
            .padding(Space::Md)
            .build()
            .with_style(|s| s.flex_grow(1.0));

        // ── Window frame ───────────────────────────────────────────
        // `overflow(Overflow::Hidden)` clips the 10 content rows to
        // the window's 180×130 frame — only ~6 rows fit visually, the
        // rest are clipped. The clipped rows still exist in the View
        // tree, so the bench (which only counts views, not pixels) is
        // unaffected.
        vstack([title_bar, content]).build().with_style(move |s| {
            s.position(Position::Absolute)
                .left(x)
                .top(y)
                .width(width)
                .height(height)
                .background(colors.surface_elevated)
                .corner_radius(Radius::Px(6.0))
                .overflow(Overflow::Hidden)
                .border(
                    1.0,
                    if is_focused {
                        colors.accent_dim
                    } else {
                        colors.divider
                    },
                )
        })
    })
}

/// One traffic-light dot — a single styled view.
fn traffic_light(color: Color) -> View {
    View::new().style(
        Style::new()
            .width(10.0)
            .height(10.0)
            .corner_radius(Radius::Px(5.0))
            .background(color),
    )
}

/// One placeholder content row inside a window. Four views: an icon
/// box, a primary label, a secondary label, and a flexible spacer.
fn window_content_row(i: usize, colors: ShellColors) -> View {
    hstack([
        View::new().style(
            Style::new()
                .width(8.0)
                .height(8.0)
                .corner_radius(Radius::Px(2.0))
                .background(colors.primary.with_alpha(0.4)),
        ),
        label(format!("Item {}", i + 1))
            .caption()
            .color(colors.text)
            .build(),
        label("·").caption().color(colors.text_secondary).build(),
        spacer().build(),
    ])
    .gap(Space::Md)
    .align(AlignItems::Center)
    .build()
}

// =============================================================================
// Sidebar (3 panel components)
// =============================================================================

fn build_sidebar(state: &OsShellState, colors: ShellColors) -> View {
    let notification_center = component("notification_center", {
        let notifications = state.notifications.clone();
        move || {
            let count = notifications.get();
            sidebar_panel(
                "Notifications",
                &format!("{} unread", count),
                count as usize,
                colors,
            )
        }
    });

    let control_center = component("control_center", {
        let volume = state.volume.clone();
        let brightness = state.brightness.clone();
        let dnd = state.dnd.clone();
        move || {
            let vol = volume.get();
            let bright = brightness.get();
            let dnd_on = dnd.get();
            // Three control rows + a body that scales with the values
            // to keep the view count stable.
            sidebar_panel(
                "Control Center",
                &format!(
                    "Vol {}  Brt {}  {}",
                    vol,
                    bright,
                    if dnd_on { "DND" } else { "On" }
                ),
                3,
                colors,
            )
        }
    });

    let lock_screen = component("lock_screen", {
        let lock_state = state.lock_state.clone();
        move || {
            let locked = lock_state.get();
            sidebar_panel(
                "Lock Screen",
                if locked { "Locked" } else { "Unlocked" },
                2,
                colors,
            )
        }
    });

    vstack([notification_center, control_center, lock_screen])
        .gap(Space::Md)
        .build()
        .with_style(|s| s.width(180.0))
}

/// Panel body shared by all three sidebar components. `body_rows`
/// produces a fixed number of placeholder rows so each sidebar panel
/// builds ~12 views: 1 frame + 1 header + 1 subtitle + N rows × 3 views.
fn sidebar_panel(title: &str, subtitle: &str, body_rows: usize, colors: ShellColors) -> View {
    let mut children: Vec<View> = Vec::with_capacity(2 + body_rows);
    children.push(label(title).caption().color(colors.text).build());
    children.push(
        label(subtitle)
            .caption()
            .color(colors.text_secondary)
            .build(),
    );
    for i in 0..body_rows {
        children.push(sidebar_row(i, colors));
    }
    vstack(children)
        .gap(Space::Sm)
        .padding(Space::Md)
        .build()
        .with_style(|s| {
            s.background(colors.surface_elevated)
                .corner_radius(Radius::Px(6.0))
        })
}

fn sidebar_row(i: usize, colors: ShellColors) -> View {
    hstack([
        View::new().style(
            Style::new()
                .width(6.0)
                .height(6.0)
                .corner_radius(Radius::Px(3.0))
                .background(colors.divider),
        ),
        label(format!("Row {}", i + 1))
            .caption()
            .color(colors.text_secondary)
            .build(),
        spacer().build(),
    ])
    .gap(Space::Md)
    .align(AlignItems::Center)
    .build()
}
