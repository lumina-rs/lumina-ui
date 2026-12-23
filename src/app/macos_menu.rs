//! Native macOS screen-top menu bar built on `muda`'s safe API.
//!
//! Always replaces winit's built-in macOS menu (which wires `Quit` / `⌘Q`
//! directly to `NSApplication::terminate:`, bypassing `on_close`) with a
//! standard app menu whose `Quit` item is a custom [`muda::MenuItem`] bound to
//! `⌘Q`. Selecting `Quit` or pressing `⌘Q` emits a [`MenuEvent`] instead of
//! terminating the process, letting the runner route it through
//! `request_close()` and `on_close`.
//!
//! When an app declares `.menu_bar(...)` under
//! [`MenuBarStyle::Platform`](super::MenuBarStyle::Platform),
//! [`MacOsAppMenu::sync_menu_bar`] reactively diffs the application's menus
//! (merged with standard Edit and Window menus) into the live `NSMenu` using
//! targeted `muda` mutations (`set_text`, `set_checked`, `set_enabled`,
//! `set_accelerator`, `insert`, `remove_at`).
//!
//! External termination sources that bypass the menu bar entirely (Dock → Quit,
//! `⌘Tab` → `Q`, logout/shutdown) still send `terminate:` directly to AppKit
//! because winit's `WinitApplicationDelegate` does not implement
//! `applicationShouldTerminate:`.

#[cfg(feature = "overlays")]
use std::rc::Rc;

#[cfg(feature = "overlays")]
use lumina::{Key, Modifier, Shortcut};
#[cfg(feature = "overlays")]
use muda::CheckMenuItem;
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};

#[cfg(feature = "overlays")]
use super::menu_bar::{MenuBarDiffState, NativeMenuBackend};
#[cfg(feature = "overlays")]
use crate::widgets::MenuBarItem;

const QUIT_MENU_ID: &str = "lumina_ui.app.quit";

#[derive(Debug, PartialEq, Eq)]
struct AppMenuLabels {
    about: Option<String>,
    hide: Option<String>,
    quit: String,
}

fn app_menu_labels(app_title: &str) -> AppMenuLabels {
    let trimmed = app_title.trim();
    if trimmed.is_empty() {
        AppMenuLabels {
            about: None,
            hide: None,
            quit: "Quit".to_string(),
        }
    } else {
        AppMenuLabels {
            about: Some(format!("About {trimmed}")),
            hide: Some(format!("Hide {trimmed}")),
            quit: format!("Quit {trimmed}"),
        }
    }
}

fn is_quit_event(event: &MenuEvent, quit_id: &MenuId) -> bool {
    event.id == *quit_id
}

/// Converts a Lumina [`Shortcut`] into a `muda` [`Accelerator`] for macOS.
#[cfg(feature = "overlays")]
pub(crate) fn shortcut_to_accelerator(shortcut: &Shortcut) -> Option<Accelerator> {
    let code = match shortcut.key {
        Key::A => Code::KeyA,
        Key::B => Code::KeyB,
        Key::C => Code::KeyC,
        Key::D => Code::KeyD,
        Key::E => Code::KeyE,
        Key::F => Code::KeyF,
        Key::G => Code::KeyG,
        Key::H => Code::KeyH,
        Key::I => Code::KeyI,
        Key::J => Code::KeyJ,
        Key::K => Code::KeyK,
        Key::L => Code::KeyL,
        Key::M => Code::KeyM,
        Key::N => Code::KeyN,
        Key::O => Code::KeyO,
        Key::P => Code::KeyP,
        Key::Q => Code::KeyQ,
        Key::R => Code::KeyR,
        Key::S => Code::KeyS,
        Key::T => Code::KeyT,
        Key::U => Code::KeyU,
        Key::V => Code::KeyV,
        Key::W => Code::KeyW,
        Key::X => Code::KeyX,
        Key::Y => Code::KeyY,
        Key::Z => Code::KeyZ,
        Key::Num0 => Code::Digit0,
        Key::Num1 => Code::Digit1,
        Key::Num2 => Code::Digit2,
        Key::Num3 => Code::Digit3,
        Key::Num4 => Code::Digit4,
        Key::Num5 => Code::Digit5,
        Key::Num6 => Code::Digit6,
        Key::Num7 => Code::Digit7,
        Key::Num8 => Code::Digit8,
        Key::Num9 => Code::Digit9,
        Key::F1 => Code::F1,
        Key::F2 => Code::F2,
        Key::F3 => Code::F3,
        Key::F4 => Code::F4,
        Key::F5 => Code::F5,
        Key::F6 => Code::F6,
        Key::F7 => Code::F7,
        Key::F8 => Code::F8,
        Key::F9 => Code::F9,
        Key::F10 => Code::F10,
        Key::F11 => Code::F11,
        Key::F12 => Code::F12,
        Key::Escape => Code::Escape,
        Key::Tab => Code::Tab,
        Key::Space => Code::Space,
        Key::Enter => Code::Enter,
        Key::Backspace => Code::Backspace,
        Key::Delete => Code::Delete,
        Key::Up => Code::ArrowUp,
        Key::Down => Code::ArrowDown,
        Key::Left => Code::ArrowLeft,
        Key::Right => Code::ArrowRight,
        Key::Home => Code::Home,
        Key::End => Code::End,
        Key::PageUp => Code::PageUp,
        Key::PageDown => Code::PageDown,
        Key::Plus | Key::Equal => Code::Equal,
        Key::Minus => Code::Minus,
        Key::Comma => Code::Comma,
        Key::Period => Code::Period,
        Key::Slash => Code::Slash,
        Key::Backslash => Code::Backslash,
        Key::Semicolon => Code::Semicolon,
        Key::Quote => Code::Quote,
        Key::Backtick => Code::Backquote,
        Key::BracketLeft => Code::BracketLeft,
        Key::BracketRight => Code::BracketRight,
        _ => return None,
    };

    let mut mods = Modifiers::empty();
    for m in &shortcut.modifiers {
        match m {
            Modifier::Primary | Modifier::Cmd => mods.insert(Modifiers::SUPER),
            Modifier::Shift => mods.insert(Modifiers::SHIFT),
            Modifier::Alt => mods.insert(Modifiers::ALT),
            Modifier::Ctrl => mods.insert(Modifiers::CONTROL),
            _ => {}
        }
    }

    let mods_opt = if mods.is_empty() { None } else { Some(mods) };
    Some(Accelerator::new(mods_opt, code))
}

#[cfg(feature = "overlays")]
struct MudaMenuBackend {
    root: Menu,
}

#[cfg(feature = "overlays")]
impl NativeMenuBackend for MudaMenuBackend {
    type SubmenuHandle = Submenu;
    type ItemHandle = MenuItem;
    type CheckHandle = CheckMenuItem;
    type SeparatorHandle = PredefinedMenuItem;
    type Error = muda::Error;

    fn create_plain(
        &mut self,
        id: &str,
        label: &str,
        enabled: bool,
        accel: Option<&Shortcut>,
    ) -> Result<MenuItem, muda::Error> {
        Ok(MenuItem::with_id(
            MenuId::new(id),
            label,
            enabled,
            accel.and_then(shortcut_to_accelerator),
        ))
    }

    fn create_check(
        &mut self,
        id: &str,
        label: &str,
        enabled: bool,
        checked: bool,
        accel: Option<&Shortcut>,
    ) -> Result<CheckMenuItem, muda::Error> {
        Ok(CheckMenuItem::with_id(
            MenuId::new(id),
            label,
            enabled,
            checked,
            accel.and_then(shortcut_to_accelerator),
        ))
    }

    fn create_submenu(&mut self, label: &str, enabled: bool) -> Result<Submenu, muda::Error> {
        Ok(Submenu::new(label, enabled))
    }

    fn create_separator(&mut self) -> Result<PredefinedMenuItem, muda::Error> {
        Ok(PredefinedMenuItem::separator())
    }

    fn create_standard_window_menu(&mut self) -> Result<Submenu, muda::Error> {
        let submenu = Submenu::new("Window", true);
        submenu.append(&PredefinedMenuItem::minimize(None))?;
        submenu.append(&PredefinedMenuItem::maximize(Some("Zoom")))?;
        submenu.append(&PredefinedMenuItem::separator())?;
        submenu.append(&PredefinedMenuItem::bring_all_to_front(None))?;
        Ok(submenu)
    }

    fn set_plain_text(&mut self, item: &MenuItem, label: &str) {
        item.set_text(label);
    }

    fn set_plain_enabled(&mut self, item: &MenuItem, enabled: bool) {
        item.set_enabled(enabled);
    }

    fn set_plain_accelerator(
        &mut self,
        item: &MenuItem,
        accel: Option<&Shortcut>,
    ) -> Result<(), muda::Error> {
        item.set_accelerator(accel.and_then(shortcut_to_accelerator))
    }

    fn set_check_text(&mut self, item: &CheckMenuItem, label: &str) {
        item.set_text(label);
    }

    fn set_check_enabled(&mut self, item: &CheckMenuItem, enabled: bool) {
        item.set_enabled(enabled);
    }

    fn set_check_checked(&mut self, item: &CheckMenuItem, checked: bool) {
        item.set_checked(checked);
    }

    fn set_check_accelerator(
        &mut self,
        item: &CheckMenuItem,
        accel: Option<&Shortcut>,
    ) -> Result<(), muda::Error> {
        item.set_accelerator(accel.and_then(shortcut_to_accelerator))
    }

    fn set_submenu_text(&mut self, submenu: &Submenu, label: &str) {
        submenu.set_text(label);
    }

    fn set_submenu_enabled(&mut self, submenu: &Submenu, enabled: bool) {
        submenu.set_enabled(enabled);
    }

    fn insert_plain(
        &mut self,
        parent: &Submenu,
        item: &MenuItem,
        position: usize,
    ) -> Result<(), muda::Error> {
        parent.insert(item, position)
    }

    fn insert_check(
        &mut self,
        parent: &Submenu,
        item: &CheckMenuItem,
        position: usize,
    ) -> Result<(), muda::Error> {
        parent.insert(item, position)
    }

    fn insert_submenu(
        &mut self,
        parent: &Submenu,
        child: &Submenu,
        position: usize,
    ) -> Result<(), muda::Error> {
        parent.insert(child, position)
    }

    fn insert_separator(
        &mut self,
        parent: &Submenu,
        sep: &PredefinedMenuItem,
        position: usize,
    ) -> Result<(), muda::Error> {
        parent.insert(sep, position)
    }

    fn remove_at(&mut self, parent: &Submenu, position: usize) {
        let _ = parent.remove_at(position);
    }

    fn insert_top_level(&mut self, submenu: &Submenu, position: usize) -> Result<(), muda::Error> {
        self.root.insert(submenu, position)
    }

    fn remove_top_level_at(&mut self, position: usize) {
        let _ = self.root.remove_at(position);
    }

    fn can_clear_accelerator_in_place(&self) -> bool {
        // `muda 0.17`'s macOS `MenuChild::set_accelerator(None)` skips
        // `setKeyEquivalent("")`, leaving the previous shortcut stuck on the
        // `NSMenuItem`. Replacing the item in place creates a fresh `NSMenuItem`
        // with an empty key equivalent and no `unsafe`.
        false
    }

    fn set_as_windows_menu(&mut self, submenu: &Submenu) {
        submenu.set_as_windows_menu_for_nsapp();
    }

    fn set_as_help_menu(&mut self, submenu: &Submenu) {
        submenu.set_as_help_menu_for_nsapp();
    }
}

/// Drained native macOS menu events ready to execute outside any `RefCell`
/// borrow of [`MacOsAppMenu`].
pub(super) struct DrainedMacOsMenuEvents {
    pub(super) quit_requested: bool,
    #[cfg(feature = "overlays")]
    pub(super) actions: Vec<Rc<dyn Fn()>>,
}

/// Owns the installed macOS application menu (and optional reactive native menu
/// bar) for the lifetime of the runner.
///
/// Keeping [`Menu`] alive is load-bearing: `muda`'s native `NSMenuItem`
/// subclasses hold raw pointers back to the menu items owned by `Menu`.
pub(super) struct MacOsAppMenu {
    #[cfg(feature = "overlays")]
    backend: MudaMenuBackend,
    #[cfg(not(feature = "overlays"))]
    _menu: Menu,
    quit_id: MenuId,
    #[cfg(feature = "overlays")]
    diff_state: MenuBarDiffState<MudaMenuBackend>,
}

impl MacOsAppMenu {
    /// Installs the default macOS application menu onto `NSApp`.
    ///
    /// Must be called on the main thread after `NSApplication` is initialized
    /// (i.e. inside the first `resumed()` callback).
    pub(super) fn install(app_title: &str) -> Result<Self, muda::Error> {
        let labels = app_menu_labels(app_title);
        let quit_id = MenuId::new(QUIT_MENU_ID);
        let quit_item = MenuItem::with_id(
            quit_id.clone(),
            &labels.quit,
            true,
            Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyQ)),
        );

        let app_submenu = Submenu::new(app_title, true);
        app_submenu.append(&PredefinedMenuItem::about(labels.about.as_deref(), None))?;
        app_submenu.append(&PredefinedMenuItem::separator())?;
        app_submenu.append(&PredefinedMenuItem::services(None))?;
        app_submenu.append(&PredefinedMenuItem::separator())?;
        app_submenu.append(&PredefinedMenuItem::hide(labels.hide.as_deref()))?;
        app_submenu.append(&PredefinedMenuItem::hide_others(None))?;
        app_submenu.append(&PredefinedMenuItem::show_all(None))?;
        app_submenu.append(&PredefinedMenuItem::separator())?;
        app_submenu.append(&quit_item)?;

        let menu = Menu::new();
        menu.append(&app_submenu)?;
        menu.init_for_nsapp();

        Ok(Self {
            #[cfg(feature = "overlays")]
            backend: MudaMenuBackend { root: menu },
            #[cfg(not(feature = "overlays"))]
            _menu: menu,
            quit_id,
            #[cfg(feature = "overlays")]
            diff_state: MenuBarDiffState::new(),
        })
    }

    /// Reconciles the native macOS menu bar against the latest `.menu_bar(...)`
    /// items using targeted `muda` mutations.
    #[cfg(feature = "overlays")]
    pub(super) fn sync_menu_bar(&mut self, menus: &[MenuBarItem]) -> Result<(), muda::Error> {
        self.diff_state.sync(&mut self.backend, menus)
    }

    /// Drains queued `muda` menu events, returning whether Quit (`⌘Q`) was
    /// triggered plus any matched item action closures to invoke after the
    /// caller drops its borrow of `MacOsAppMenu`.
    ///
    /// Note: `muda::MenuEvent::receiver()` is process-global. Using it directly
    /// avoids installing a global `set_event_handler` `OnceCell`; if a unified
    /// native menu bar + tray dispatcher is added later, both should share one
    /// router over `MenuEvent`.
    pub(super) fn drain_events(&self) -> DrainedMacOsMenuEvents {
        let mut quit_requested = false;
        #[cfg(feature = "overlays")]
        let mut actions = Vec::new();
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if is_quit_event(&event, &self.quit_id) {
                quit_requested = true;
            } else {
                #[cfg(feature = "overlays")]
                if let Some(action) = self.diff_state.action(event.id.as_ref()) {
                    actions.push(action);
                }
            }
        }
        DrainedMacOsMenuEvents {
            quit_requested,
            #[cfg(feature = "overlays")]
            actions,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_menu_labels_include_non_empty_title() {
        assert_eq!(
            app_menu_labels("Lumina Builder"),
            AppMenuLabels {
                about: Some("About Lumina Builder".to_string()),
                hide: Some("Hide Lumina Builder".to_string()),
                quit: "Quit Lumina Builder".to_string(),
            }
        );
    }

    #[test]
    fn app_menu_labels_fall_back_when_title_is_blank() {
        assert_eq!(
            app_menu_labels("   "),
            AppMenuLabels {
                about: None,
                hide: None,
                quit: "Quit".to_string(),
            }
        );
    }

    #[test]
    fn quit_event_matcher_only_matches_quit_id() {
        let quit_id = MenuId::new(QUIT_MENU_ID);
        assert!(is_quit_event(
            &MenuEvent {
                id: MenuId::new(QUIT_MENU_ID)
            },
            &quit_id
        ));
        assert!(!is_quit_event(
            &MenuEvent {
                id: MenuId::new("other.action")
            },
            &quit_id
        ));
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn shortcut_to_accelerator_maps_primary_to_super_and_preserves_keys() {
        let save = shortcut_to_accelerator(&Shortcut::save()).expect("save accel");
        assert_eq!(save, Accelerator::new(Some(Modifiers::SUPER), Code::KeyS));

        let save_as = shortcut_to_accelerator(&Shortcut::with_modifiers(
            [Modifier::Primary, Modifier::Shift],
            Key::S,
        ))
        .expect("save as accel");
        assert_eq!(
            save_as,
            Accelerator::new(Some(Modifiers::SUPER | Modifiers::SHIFT), Code::KeyS)
        );

        let zoom_in = shortcut_to_accelerator(&Shortcut::new(Modifier::Primary, Key::Plus))
            .expect("zoom in accel");
        assert_eq!(
            zoom_in,
            Accelerator::new(Some(Modifiers::SUPER), Code::Equal)
        );
    }
}
