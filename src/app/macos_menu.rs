//! Default macOS screen-top application menu.
//!
//! Replaces winit's built-in macOS menu (which wires `Quit` / `⌘Q` directly to
//! `NSApplication::terminate:`, bypassing `on_close`) with an identical standard
//! app menu whose `Quit` item is a custom [`muda::MenuItem`] bound to `⌘Q`.
//! Selecting `Quit` or pressing `⌘Q` emits a [`MenuEvent`] instead of
//! terminating the process, letting the runner route it through
//! `request_close()` and `on_close`.
//!
//! External termination sources that bypass the menu bar entirely (Dock → Quit,
//! `⌘Tab` → `Q`, logout/shutdown) still send `terminate:` directly to AppKit
//! because winit's `WinitApplicationDelegate` does not implement
//! `applicationShouldTerminate:`.

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};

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

/// Owns the installed macOS application menu for the lifetime of the runner.
///
/// Keeping [`Menu`] alive is load-bearing: `muda`'s native `NSMenuItem`
/// subclasses hold raw pointers back to the menu items owned by `Menu`.
pub(super) struct MacOsAppMenu {
    _menu: Menu,
    quit_id: MenuId,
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
            _menu: menu,
            quit_id,
        })
    }

    /// Drains queued `muda` menu events and reports whether the app's Quit item
    /// (or its `⌘Q` key equivalent) was triggered since the last check.
    ///
    /// Note: `muda::MenuEvent::receiver()` is process-global. Using it directly
    /// avoids installing a global `set_event_handler` `OnceCell`; if a unified
    /// native menu bar + tray dispatcher is added later, both should share one
    /// router over `MenuEvent`.
    pub(super) fn take_quit_requested(&self) -> bool {
        let mut quit = false;
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if is_quit_event(&event, &self.quit_id) {
                quit = true;
            }
        }
        quit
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
}
