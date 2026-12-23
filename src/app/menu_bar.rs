//! Platform-independent app menu bar model, shortcut extraction, collision
//! detection, standard-menu merging, and reactive diff engine.
//!
//! On macOS with [`MenuBarStyle::Platform`], the diff engine drives the native
//! `muda` menu bar in `macos_menu.rs` using targeted mutations (`set_text`,
//! `set_checked`, `set_enabled`, `set_accelerator`, `insert`, `remove_at`).
//! Keeping the diff logic behind [`NativeMenuBackend`] lets every platform
//! run exhaustive call-counting unit tests without needing AppKit.

use std::collections::HashSet;
use std::rc::Rc;

use lumina::{Key, Modifier, Shortcut};

use crate::app::{ActionId, ActionRegistry};
use crate::widgets::{MenuBarItem, MenuEntry};

/// Controls where an application's [`AppBuilder::menu_bar`](crate::AppBuilder::menu_bar)
/// is presented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MenuBarStyle {
    /// Use the native screen-top menu bar on macOS and the drawn [`MenuBar`](crate::MenuBar)
    /// widget above the app view on Windows, Linux, and the web (default).
    #[default]
    Platform,
    /// Always render the drawn [`MenuBar`](crate::MenuBar) widget inside the
    /// window above the app view, including on macOS.
    ///
    /// On macOS, the screen-top bar keeps only the minimal application menu
    /// (About, Services, Hide, Hide Others, Show All, and Quit / `⌘Q`), so no
    /// native menu item claims application shortcuts; all menu shortcuts
    /// dispatch through the runner.
    Drawn,
}

impl MenuBarStyle {
    /// Returns `true` when this style installs a native macOS screen-top menu bar.
    #[inline]
    pub(crate) const fn uses_native_bar(self) -> bool {
        cfg!(target_os = "macos") && matches!(self, Self::Platform)
    }

    /// Returns `true` when the runner renders a drawn menu bar inside the window.
    #[inline]
    pub(crate) const fn draws_in_window(self) -> bool {
        !self.uses_native_bar()
    }
}

/// Returns `true` if `shortcut` carries a command-class modifier (`Primary`,
/// `Cmd`, or `Ctrl`) or is a function key (`F1`–`F12`).
///
/// Only command-class shortcuts are safe to attach as native macOS `NSMenuItem`
/// key equivalents (which AppKit intercepts before the window's focused text
/// field or IME). Bare keys (`Backspace`, `V`) and `Shift`-only or `Option`-only
/// chords (`Shift+G`, `Option+S`) can type characters or diacritics inside text
/// fields, so they stay off `NSMenuItem` and dispatch through the runner only
/// when no text field wants IME.
pub(crate) fn is_command_shortcut(shortcut: &Shortcut) -> bool {
    let has_cmd_mod = shortcut
        .modifiers
        .iter()
        .any(|m| matches!(m, Modifier::Primary | Modifier::Cmd | Modifier::Ctrl));
    if has_cmd_mod {
        return true;
    }
    matches!(
        shortcut.key,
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

/// A flattened shortcut binding extracted from the latest `.menu_bar(...)` run.
#[derive(Clone)]
pub(crate) struct MenuShortcutEntry {
    pub(crate) shortcut: Shortcut,
    pub(crate) label: String,
    pub(crate) disabled: bool,
    pub(crate) action: Option<Rc<dyn Fn()>>,
}

/// Extracts all shortcut bindings from `menus` (including nested submenus).
pub(crate) fn collect_menu_shortcuts(menus: &[MenuBarItem]) -> Vec<MenuShortcutEntry> {
    let mut out = Vec::new();
    for menu in menus {
        collect_entries_shortcuts(&menu.entries, &mut out);
    }
    out
}

fn collect_entries_shortcuts(entries: &[MenuEntry], out: &mut Vec<MenuShortcutEntry>) {
    for entry in entries {
        if let MenuEntry::Item(item) = entry {
            if let Some(ref sc) = item.shortcut {
                out.push(MenuShortcutEntry {
                    shortcut: sc.clone(),
                    label: item.label.clone(),
                    disabled: item.disabled,
                    action: item.action.clone(),
                });
            }
            if let Some(ref children) = item.submenu {
                collect_entries_shortcuts(children, out);
            }
        }
    }
}

/// Logs a one-time warning for every shortcut declared on both a menu item and
/// an `AppBuilder::shortcut` / `global_shortcut` / `action`.
///
/// The menu item always takes precedence on every platform so macOS (where the
/// native menu claims key equivalents first) and Windows/Linux/Drawn behave
/// identically.
pub(crate) fn warn_shortcut_collisions(
    menu_shortcuts: &[MenuShortcutEntry],
    app_shortcuts: &[(Option<ActionId>, Shortcut, String)],
    actions: &ActionRegistry,
    warned: &mut HashSet<(Shortcut, String, String)>,
) {
    for menu_sc in menu_shortcuts {
        let menu_norm = menu_sc.shortcut.normalized();
        for (action_id, app_shortcut, app_name) in app_shortcuts {
            let matches = if let Some(id) = action_id {
                actions
                    .shortcut(*id)
                    .is_some_and(|s| s.normalized() == menu_norm)
            } else {
                app_shortcut.normalized() == menu_norm
            };
            if matches {
                let key = (menu_norm.clone(), menu_sc.label.clone(), app_name.clone());
                if warned.insert(key) {
                    tracing::warn!(
                        shortcut = %menu_norm.display(),
                        menu_item = %menu_sc.label,
                        app_shortcut = %app_name,
                        "Shortcut {} is bound on both menu item {:?} and AppBuilder shortcut {:?}; the menu item wins",
                        menu_norm.display(),
                        menu_sc.label,
                        app_name,
                    );
                }
            }
        }
    }
}

/// Outcome of checking whether a keypress matches an active menu shortcut.
pub(crate) enum MenuKeyOutcome {
    /// No active menu shortcut matched this key chord.
    NoMatch,
    /// A menu shortcut matched (either ran its action, was disabled, or is
    /// claimed by a native menu item) — stop dispatching so colliding
    /// `AppBuilder::shortcut` entries cannot also run.
    Claimed,
}

/// Attempts to dispatch a keypress against the latest `.menu_bar(...)`
/// shortcuts.
///
/// - Skips items already claimed by the native macOS menu bar (`native_bound`),
///   since AppKit fires those directly and only delivers the key release to winit.
/// - When `tree_consumed` is `true`, a matching menu item does NOT fire (for
///   example, a focused `TextInput` already handled `Ctrl+C`), and still
///   returns `Claimed` if a colliding `global_shortcut` would otherwise run.
/// - Command-class shortcuts (`Ctrl+S` / `⌘S`, `F5`) fire even when a text
///   widget has IME focus (matching macOS menus and Windows accelerators);
///   bare or `Shift`-only shortcuts (`Backspace`, `Shift+G`) stand down when
///   `ime_focused` is `true`.
/// - A disabled matching item runs nothing and claims the key so a colliding
///   app shortcut cannot fire behind it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_menu_shortcut(
    menu_shortcuts: &[MenuShortcutEntry],
    key: Key,
    ctrl: bool,
    shift: bool,
    alt: bool,
    cmd: bool,
    tree_consumed: bool,
    ime_focused: bool,
) -> MenuKeyOutcome {
    for entry in menu_shortcuts {
        if !entry.shortcut.matches(key, ctrl, shift, alt, cmd) {
            continue;
        }
        if tree_consumed {
            return MenuKeyOutcome::Claimed;
        }
        if ime_focused && !is_command_shortcut(&entry.shortcut) {
            return MenuKeyOutcome::NoMatch;
        }
        if !entry.disabled
            && let Some(ref action) = entry.action
        {
            action();
        }
        return MenuKeyOutcome::Claimed;
    }
    MenuKeyOutcome::NoMatch
}

/// Wraps an app root view with a reactive drawn [`MenuBar`](crate::MenuBar)
/// pinned above the content (outside any root scroll container).
pub(crate) fn wrap_with_drawn_menu_bar(
    content: lumina::View,
    items: Rc<std::cell::RefCell<Vec<MenuBarItem>>>,
    revision: lumina::Signal<u64>,
) -> lumina::View {
    let bar = crate::component("app-menu-bar", move || {
        let _ = revision.get();
        let current = items.borrow().clone();
        crate::widgets::menu_bar(current).build()
    });
    let body = lumina::View::new()
        .key("app-menu-bar-body")
        .style(
            lumina::Style::new()
                .column()
                .width_percent(100.0)
                .flex_grow(1.0)
                .min_height(0.0),
        )
        .child(content);
    lumina::View::new()
        .key("app-menu-bar-shell")
        .style(
            lumina::Style::new()
                .column()
                .width_percent(100.0)
                .height_percent(100.0),
        )
        .child(bar)
        .child(body)
}

// =============================================================================
// Standard-menu merge & reactive diff engine
// =============================================================================

#[cfg(any(target_os = "macos", test))]
mod native_diff {
    use std::collections::{HashMap, HashSet};
    use std::rc::Rc;

    use lumina::Shortcut;

    use super::is_command_shortcut;
    use crate::widgets::{MenuBarItem, MenuEntry, MenuItem, edit_menu};

    /// Native platform role for a top-level menu in the macOS menu bar.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum TopLevelRole {
        /// Ordinary application menu (File, Edit, View, Tools, etc.).
        Custom,
        /// Registered with `NSApp.windowsMenu` so AppKit lists open windows.
        Window,
        /// Registered with `NSApp.helpMenu` so AppKit attaches the Help search field.
        Help,
        /// Synthesized standard macOS Window menu (Minimize, Zoom, Bring All to Front).
        StandardWindow,
    }

    /// Merged top-level menu description ready for diffing against a native backend.
    pub(crate) struct MergedMenu {
        pub(crate) title: String,
        pub(crate) role: TopLevelRole,
        pub(crate) entries: Vec<MenuEntry>,
    }

    /// Merges standard macOS menus (`Edit` and `Window`) around the application's
    /// own `MenuBarItem`s without duplicating menus the application already supplies.
    ///
    /// - If the app does not provide an `"Edit"` menu (case-insensitive), inserts
    ///   [`edit_menu()`] immediately after `"File"` (or first if there is no `"File"`).
    /// - If the app does not provide a `"Window"` menu (case-insensitive), inserts
    ///   a synthesized standard `Window` menu immediately before `"Help"` (or last
    ///   if there is no `"Help"`).
    /// - Marks any `"Window"` menu with [`TopLevelRole::Window`] (or
    ///   [`TopLevelRole::StandardWindow`]) and any `"Help"` menu with
    ///   [`TopLevelRole::Help`].
    pub(crate) fn merge_standard_menus(app_menus: &[MenuBarItem]) -> Vec<MergedMenu> {
        let has_edit = app_menus
            .iter()
            .any(|m| m.label.eq_ignore_ascii_case("edit"));
        let has_window = app_menus
            .iter()
            .any(|m| m.label.eq_ignore_ascii_case("window"));

        let mut merged: Vec<MergedMenu> = Vec::with_capacity(app_menus.len() + 2);
        let mut inserted_edit = has_edit;
        let mut inserted_window = has_window;

        let file_idx = app_menus
            .iter()
            .position(|m| m.label.eq_ignore_ascii_case("file"));

        if !inserted_edit && file_idx.is_none() {
            let edit = edit_menu();
            merged.push(MergedMenu {
                title: edit.label,
                role: TopLevelRole::Custom,
                entries: edit.entries,
            });
            inserted_edit = true;
        }

        for (idx, menu) in app_menus.iter().enumerate() {
            let is_window = menu.label.eq_ignore_ascii_case("window");
            let is_help = menu.label.eq_ignore_ascii_case("help");

            if is_help && !inserted_window {
                merged.push(MergedMenu {
                    title: "Window".to_string(),
                    role: TopLevelRole::StandardWindow,
                    entries: Vec::new(),
                });
                inserted_window = true;
            }

            let role = if is_window {
                TopLevelRole::Window
            } else if is_help {
                TopLevelRole::Help
            } else {
                TopLevelRole::Custom
            };
            merged.push(MergedMenu {
                title: menu.label.clone(),
                role,
                entries: menu.entries.clone(),
            });

            if !inserted_edit && file_idx == Some(idx) {
                let edit = edit_menu();
                merged.push(MergedMenu {
                    title: edit.label,
                    role: TopLevelRole::Custom,
                    entries: edit.entries,
                });
                inserted_edit = true;
            }
        }

        if !inserted_window {
            merged.push(MergedMenu {
                title: "Window".to_string(),
                role: TopLevelRole::StandardWindow,
                entries: Vec::new(),
            });
        }

        merged
    }

    /// Abstract native menu backend driven by [`MenuBarDiffState`].
    ///
    /// Implemented by `MudaMenuBackend` on macOS and by a recording mock backend in
    /// cross-platform unit tests.
    pub(crate) trait NativeMenuBackend {
        type SubmenuHandle;
        type ItemHandle;
        type CheckHandle;
        type SeparatorHandle;
        type Error;

        fn create_plain(
            &mut self,
            id: &str,
            label: &str,
            enabled: bool,
            accel: Option<&Shortcut>,
        ) -> Result<Self::ItemHandle, Self::Error>;

        fn create_check(
            &mut self,
            id: &str,
            label: &str,
            enabled: bool,
            checked: bool,
            accel: Option<&Shortcut>,
        ) -> Result<Self::CheckHandle, Self::Error>;

        fn create_submenu(
            &mut self,
            label: &str,
            enabled: bool,
        ) -> Result<Self::SubmenuHandle, Self::Error>;

        fn create_separator(&mut self) -> Result<Self::SeparatorHandle, Self::Error>;

        fn create_standard_window_menu(&mut self) -> Result<Self::SubmenuHandle, Self::Error>;

        fn set_plain_text(&mut self, item: &Self::ItemHandle, label: &str);
        fn set_plain_enabled(&mut self, item: &Self::ItemHandle, enabled: bool);
        fn set_plain_accelerator(
            &mut self,
            item: &Self::ItemHandle,
            accel: Option<&Shortcut>,
        ) -> Result<(), Self::Error>;

        fn set_check_text(&mut self, item: &Self::CheckHandle, label: &str);
        fn set_check_enabled(&mut self, item: &Self::CheckHandle, enabled: bool);
        fn set_check_checked(&mut self, item: &Self::CheckHandle, checked: bool);
        fn set_check_accelerator(
            &mut self,
            item: &Self::CheckHandle,
            accel: Option<&Shortcut>,
        ) -> Result<(), Self::Error>;

        fn set_submenu_text(&mut self, submenu: &Self::SubmenuHandle, label: &str);
        fn set_submenu_enabled(&mut self, submenu: &Self::SubmenuHandle, enabled: bool);

        fn insert_plain(
            &mut self,
            parent: &Self::SubmenuHandle,
            item: &Self::ItemHandle,
            position: usize,
        ) -> Result<(), Self::Error>;

        fn insert_check(
            &mut self,
            parent: &Self::SubmenuHandle,
            item: &Self::CheckHandle,
            position: usize,
        ) -> Result<(), Self::Error>;

        fn insert_submenu(
            &mut self,
            parent: &Self::SubmenuHandle,
            child: &Self::SubmenuHandle,
            position: usize,
        ) -> Result<(), Self::Error>;

        fn insert_separator(
            &mut self,
            parent: &Self::SubmenuHandle,
            sep: &Self::SeparatorHandle,
            position: usize,
        ) -> Result<(), Self::Error>;

        fn remove_at(&mut self, parent: &Self::SubmenuHandle, position: usize);

        /// Inserts a top-level submenu into the root menu bar at `position`
        /// (where `0` is the permanent macOS application menu, so custom menus
        /// start at `1`).
        fn insert_top_level(
            &mut self,
            submenu: &Self::SubmenuHandle,
            position: usize,
        ) -> Result<(), Self::Error>;

        fn remove_top_level_at(&mut self, position: usize);

        /// Returns `false` if the backend cannot clear an existing accelerator
        /// in place (for example, `muda 0.17` on macOS skips
        /// `setKeyEquivalent("")` when `set_accelerator(None)` is called).
        /// When `false`, transitioning an entry's accelerator from `Some(_)` to
        /// `None` replaces that entry in place instead.
        fn can_clear_accelerator_in_place(&self) -> bool {
            true
        }

        fn set_as_windows_menu(&mut self, submenu: &Self::SubmenuHandle);
        fn set_as_help_menu(&mut self, submenu: &Self::SubmenuHandle);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum EntryKind {
        Plain,
        Check,
        Submenu,
        Separator,
        Section,
    }

    /// Normalized target description of a single menu entry for diffing.
    struct TargetEntry {
        kind: EntryKind,
        key: Option<String>,
        label: String,
        enabled: bool,
        checked: bool,
        accelerator: Option<Shortcut>,
        action: Option<Rc<dyn Fn()>>,
        children: Vec<TargetEntry>,
    }

    impl TargetEntry {
        fn from_menu_entry(entry: &MenuEntry) -> Self {
            match entry {
                MenuEntry::Separator => Self {
                    kind: EntryKind::Separator,
                    key: None,
                    label: String::new(),
                    enabled: false,
                    checked: false,
                    accelerator: None,
                    action: None,
                    children: Vec::new(),
                },
                MenuEntry::Section { label } => Self {
                    kind: EntryKind::Section,
                    key: None,
                    label: label.clone(),
                    enabled: false,
                    checked: false,
                    accelerator: None,
                    action: None,
                    children: Vec::new(),
                },
                MenuEntry::Item(item) => Self::from_menu_item(item),
            }
        }

        fn from_menu_item(item: &MenuItem) -> Self {
            let accel = item
                .shortcut
                .as_ref()
                .filter(|sc| is_command_shortcut(sc))
                .map(Shortcut::normalized);
            if let Some(ref children) = item.submenu {
                Self {
                    kind: EntryKind::Submenu,
                    key: item.key.clone(),
                    label: item.label.clone(),
                    enabled: !item.disabled,
                    checked: false,
                    accelerator: None,
                    action: None,
                    children: children.iter().map(Self::from_menu_entry).collect(),
                }
            } else if let Some(checked) = item.checked {
                Self {
                    kind: EntryKind::Check,
                    key: item.key.clone(),
                    label: item.label.clone(),
                    enabled: !item.disabled,
                    checked,
                    accelerator: accel,
                    action: item.action.clone(),
                    children: Vec::new(),
                }
            } else {
                Self {
                    kind: EntryKind::Plain,
                    key: item.key.clone(),
                    label: item.label.clone(),
                    enabled: !item.disabled,
                    checked: false,
                    accelerator: accel,
                    action: item.action.clone(),
                    children: Vec::new(),
                }
            }
        }
    }

    enum LiveEntry<B: NativeMenuBackend> {
        Plain {
            id: String,
            key: Option<String>,
            label: String,
            enabled: bool,
            accelerator: Option<Shortcut>,
            handle: B::ItemHandle,
        },
        Check {
            id: String,
            key: Option<String>,
            label: String,
            enabled: bool,
            checked: bool,
            accelerator: Option<Shortcut>,
            handle: B::CheckHandle,
        },
        Submenu {
            key: Option<String>,
            label: String,
            enabled: bool,
            handle: B::SubmenuHandle,
            children: Vec<LiveEntry<B>>,
        },
        Separator {
            _handle: B::SeparatorHandle,
        },
        Section {
            label: String,
            handle: B::ItemHandle,
        },
    }

    impl<B: NativeMenuBackend> LiveEntry<B> {
        fn kind(&self) -> EntryKind {
            match self {
                Self::Plain { .. } => EntryKind::Plain,
                Self::Check { .. } => EntryKind::Check,
                Self::Submenu { .. } => EntryKind::Submenu,
                Self::Separator { .. } => EntryKind::Separator,
                Self::Section { .. } => EntryKind::Section,
            }
        }

        fn key(&self) -> Option<&str> {
            match self {
                Self::Plain { key, .. } | Self::Check { key, .. } | Self::Submenu { key, .. } => {
                    key.as_deref()
                }
                Self::Separator { .. } | Self::Section { .. } => None,
            }
        }

        fn has_accelerator(&self) -> bool {
            match self {
                Self::Plain { accelerator, .. } | Self::Check { accelerator, .. } => {
                    accelerator.is_some()
                }
                Self::Submenu { .. } | Self::Separator { .. } | Self::Section { .. } => false,
            }
        }
    }

    struct LiveTopLevel<B: NativeMenuBackend> {
        title: String,
        role: TopLevelRole,
        handle: B::SubmenuHandle,
        entries: Vec<LiveEntry<B>>,
    }

    /// Owns the live native menu tree shadow state and computes minimal mutations
    /// between successive `.menu_bar(...)` runs.
    pub(crate) struct MenuBarDiffState<B: NativeMenuBackend> {
        top_level: Vec<LiveTopLevel<B>>,
        next_id: u64,
        actions: HashMap<String, Rc<dyn Fn()>>,
    }

    impl<B: NativeMenuBackend> MenuBarDiffState<B> {
        pub(crate) fn new() -> Self {
            Self {
                top_level: Vec::new(),
                next_id: 1,
                actions: HashMap::new(),
            }
        }

        /// Looks up the latest action closure registered for a native menu item ID.
        pub(crate) fn action(&self, id: &str) -> Option<Rc<dyn Fn()>> {
            self.actions.get(id).cloned()
        }

        #[cfg(test)]
        pub(super) fn entry_id(&self, menu_idx: usize, entry_idx: usize) -> Option<String> {
            match self.top_level.get(menu_idx)?.entries.get(entry_idx)? {
                LiveEntry::Plain { id, .. } | LiveEntry::Check { id, .. } => Some(id.clone()),
                _ => None,
            }
        }

        /// Reconciles the native menu bar against `app_menus`, applying only the
        /// minimal set of backend calls needed and refreshing the `id -> action` map.
        pub(crate) fn sync(
            &mut self,
            backend: &mut B,
            app_menus: &[MenuBarItem],
        ) -> Result<(), B::Error> {
            self.actions.clear();
            let targets = merge_standard_menus(app_menus);

            // Match top-level menus by `(title, is_standard_window)`.
            let matches = match_top_level(&self.top_level, &targets);
            let anchored = lis_indices(&matches);

            // Remove unanchored top-level menus from right to left.
            // Index 0 in the root `Menu` is always the macOS App menu, so top-level
            // menus live at root index `i + 1`.
            for i in (0..self.top_level.len()).rev() {
                if !anchored.contains(&i) {
                    backend.remove_top_level_at(i + 1);
                    self.top_level.remove(i);
                }
            }

            let mut new_top_level: Vec<LiveTopLevel<B>> = Vec::with_capacity(targets.len());
            let mut live_iter = self.top_level.drain(..);
            let mut next_live = live_iter.next();

            for (j, target) in targets.iter().enumerate() {
                let is_anchored = matches[j].is_some_and(|old_i| anchored.contains(&old_i));
                let mut live_menu = if is_anchored {
                    let mut existing = match next_live.take() {
                        Some(m) => m,
                        None => create_top_level(backend, target)?,
                    };
                    next_live = live_iter.next();
                    if existing.title != target.title {
                        backend.set_submenu_text(&existing.handle, &target.title);
                        existing.title = target.title.clone();
                    }
                    if existing.role != target.role {
                        existing.role = target.role;
                        apply_top_level_role(backend, &existing.handle, target.role);
                    }
                    existing
                } else {
                    let created = create_top_level(backend, target)?;
                    backend.insert_top_level(&created.handle, j + 1)?;
                    apply_top_level_role(backend, &created.handle, target.role);
                    created
                };

                if live_menu.role != TopLevelRole::StandardWindow {
                    let target_entries: Vec<TargetEntry> = target
                        .entries
                        .iter()
                        .map(TargetEntry::from_menu_entry)
                        .collect();
                    diff_entries(
                        backend,
                        &live_menu.handle,
                        &mut live_menu.entries,
                        &target_entries,
                        &mut self.next_id,
                        &mut self.actions,
                    )?;
                }

                new_top_level.push(live_menu);
            }

            drop(live_iter);
            self.top_level = new_top_level;
            Ok(())
        }
    }

    fn create_top_level<B: NativeMenuBackend>(
        backend: &mut B,
        target: &MergedMenu,
    ) -> Result<LiveTopLevel<B>, B::Error> {
        let handle = if target.role == TopLevelRole::StandardWindow {
            backend.create_standard_window_menu()?
        } else {
            backend.create_submenu(&target.title, true)?
        };
        Ok(LiveTopLevel {
            title: target.title.clone(),
            role: target.role,
            handle,
            entries: Vec::new(),
        })
    }

    fn apply_top_level_role<B: NativeMenuBackend>(
        backend: &mut B,
        submenu: &B::SubmenuHandle,
        role: TopLevelRole,
    ) {
        match role {
            TopLevelRole::Window | TopLevelRole::StandardWindow => {
                backend.set_as_windows_menu(submenu)
            }
            TopLevelRole::Help => backend.set_as_help_menu(submenu),
            TopLevelRole::Custom => {}
        }
    }

    fn match_top_level<B: NativeMenuBackend>(
        old: &[LiveTopLevel<B>],
        new: &[MergedMenu],
    ) -> Vec<Option<usize>> {
        let mut used = vec![false; old.len()];
        let mut matches = vec![None; new.len()];

        for (j, target) in new.iter().enumerate() {
            let target_is_std_win = target.role == TopLevelRole::StandardWindow;
            if let Some((i, _)) = old.iter().enumerate().find(|(i, existing)| {
                !used[*i]
                    && (existing.role == TopLevelRole::StandardWindow) == target_is_std_win
                    && existing.title == target.title
            }) {
                used[i] = true;
                matches[j] = Some(i);
            }
        }
        matches
    }

    fn alloc_id(next_id: &mut u64) -> String {
        let id = *next_id;
        *next_id = next_id.saturating_add(1);
        format!("lumina_ui.menu.{id}")
    }

    /// Diffs `live` entries inside `parent` against `targets`, performing the
    /// minimal removals, insertions, and in-place property updates.
    fn diff_entries<B: NativeMenuBackend>(
        backend: &mut B,
        parent: &B::SubmenuHandle,
        live: &mut Vec<LiveEntry<B>>,
        targets: &[TargetEntry],
        next_id: &mut u64,
        actions: &mut HashMap<String, Rc<dyn Fn()>>,
    ) -> Result<(), B::Error> {
        let matches = match_entries(live, targets);
        let anchored = lis_indices(&matches);

        // Step 1: Remove every unanchored old entry from right to left so positions
        // stay valid during removal.
        for i in (0..live.len()).rev() {
            if !anchored.contains(&i) {
                backend.remove_at(parent, i);
                live.remove(i);
            }
        }

        // Step 2: Walk targets left-to-right. Surviving anchored entries sit in exact
        // relative order in `live`; unanchored targets are created and inserted at `j`.
        let mut new_live: Vec<LiveEntry<B>> = Vec::with_capacity(targets.len());
        let mut remaining = live.drain(..);
        let mut next_anchored = remaining.next();

        for (j, target) in targets.iter().enumerate() {
            let is_anchored = matches[j].is_some_and(|old_i| anchored.contains(&old_i));
            let entry = if is_anchored {
                let mut existing = match next_anchored.take() {
                    Some(e) => e,
                    None => create_and_insert_entry(backend, parent, j, target, next_id, actions)?,
                };
                next_anchored = remaining.next();
                if !backend.can_clear_accelerator_in_place()
                    && existing.has_accelerator()
                    && target.accelerator.is_none()
                {
                    backend.remove_at(parent, j);
                    create_and_insert_entry(backend, parent, j, target, next_id, actions)?
                } else {
                    patch_entry_in_place(backend, &mut existing, target, next_id, actions)?;
                    existing
                }
            } else {
                create_and_insert_entry(backend, parent, j, target, next_id, actions)?
            };
            new_live.push(entry);
        }

        drop(remaining);
        *live = new_live;
        Ok(())
    }

    /// Matches target entries against existing live entries:
    /// 1. Keyed items match keyed old items with the same key and same `EntryKind`.
    /// 2. Remaining unkeyed items match by exact position first (if same kind),
    ///    then by suffix alignment (preserving trailing items when a keyed list
    ///    above them grows or shrinks), then forward order.
    fn match_entries<B: NativeMenuBackend>(
        old: &[LiveEntry<B>],
        new: &[TargetEntry],
    ) -> Vec<Option<usize>> {
        let mut used = vec![false; old.len()];
        let mut matches = vec![None; new.len()];

        // Pass 1: keyed matches (same key + same kind).
        let mut keyed_old: HashMap<&str, usize> = HashMap::new();
        for (i, entry) in old.iter().enumerate() {
            if let Some(k) = entry.key() {
                keyed_old.entry(k).or_insert(i);
            }
        }
        for (j, target) in new.iter().enumerate() {
            if let Some(ref k) = target.key
                && let Some(&i) = keyed_old.get(k.as_str())
                && !used[i]
                && old[i].kind() == target.kind
            {
                used[i] = true;
                matches[j] = Some(i);
            }
        }

        // Pass 2: exact-position unkeyed matches.
        for (j, target) in new.iter().enumerate() {
            if matches[j].is_none()
                && target.key.is_none()
                && j < old.len()
                && !used[j]
                && old[j].key().is_none()
                && old[j].kind() == target.kind
            {
                used[j] = true;
                matches[j] = Some(j);
            }
        }

        // Pass 3: suffix-aligned unkeyed matches (so appending/prepending to a
        // keyed section above does not churn trailing separators/items).
        let mut oi = old.len();
        let mut nj = new.len();
        while oi > 0 && nj > 0 {
            oi -= 1;
            nj -= 1;
            if matches[nj].is_some() || used[oi] {
                continue;
            }
            if new[nj].key.is_none() && old[oi].key().is_none() && old[oi].kind() == new[nj].kind {
                used[oi] = true;
                matches[nj] = Some(oi);
            } else {
                break;
            }
        }

        matches
    }

    /// Computes the set of old indices belonging to the Longest Increasing
    /// Subsequence of `matches`, so the maximum number of existing native menu
    /// items stay anchored without removal or re-insertion.
    fn lis_indices(matches: &[Option<usize>]) -> HashSet<usize> {
        let seq: Vec<usize> = matches.iter().filter_map(|&m| m).collect();
        if seq.is_empty() {
            return HashSet::new();
        }

        let n = seq.len();
        let mut tails: Vec<usize> = Vec::with_capacity(n);
        let mut tail_pos: Vec<usize> = Vec::with_capacity(n);
        let mut prev: Vec<Option<usize>> = vec![None; n];

        for (idx, &val) in seq.iter().enumerate() {
            let pos = tails.partition_point(|&t| t < val);
            if pos > 0 {
                prev[idx] = Some(tail_pos[pos - 1]);
            }
            if pos == tails.len() {
                tails.push(val);
                tail_pos.push(idx);
            } else {
                tails[pos] = val;
                tail_pos[pos] = idx;
            }
        }

        let mut result = HashSet::with_capacity(tails.len());
        let mut cur = tail_pos.last().copied();
        while let Some(i) = cur {
            result.insert(seq[i]);
            cur = prev[i];
        }
        result
    }

    fn create_and_insert_entry<B: NativeMenuBackend>(
        backend: &mut B,
        parent: &B::SubmenuHandle,
        position: usize,
        target: &TargetEntry,
        next_id: &mut u64,
        actions: &mut HashMap<String, Rc<dyn Fn()>>,
    ) -> Result<LiveEntry<B>, B::Error> {
        match target.kind {
            EntryKind::Plain => {
                let id = alloc_id(next_id);
                let handle = backend.create_plain(
                    &id,
                    &target.label,
                    target.enabled,
                    target.accelerator.as_ref(),
                )?;
                backend.insert_plain(parent, &handle, position)?;
                if let Some(ref action) = target.action {
                    actions.insert(id.clone(), Rc::clone(action));
                }
                Ok(LiveEntry::Plain {
                    id,
                    key: target.key.clone(),
                    label: target.label.clone(),
                    enabled: target.enabled,
                    accelerator: target.accelerator.clone(),
                    handle,
                })
            }
            EntryKind::Check => {
                let id = alloc_id(next_id);
                let handle = backend.create_check(
                    &id,
                    &target.label,
                    target.enabled,
                    target.checked,
                    target.accelerator.as_ref(),
                )?;
                backend.insert_check(parent, &handle, position)?;
                if let Some(ref action) = target.action {
                    actions.insert(id.clone(), Rc::clone(action));
                }
                Ok(LiveEntry::Check {
                    id,
                    key: target.key.clone(),
                    label: target.label.clone(),
                    enabled: target.enabled,
                    checked: target.checked,
                    accelerator: target.accelerator.clone(),
                    handle,
                })
            }
            EntryKind::Submenu => {
                let handle = backend.create_submenu(&target.label, target.enabled)?;
                let mut children = Vec::with_capacity(target.children.len());
                diff_entries(
                    backend,
                    &handle,
                    &mut children,
                    &target.children,
                    next_id,
                    actions,
                )?;
                backend.insert_submenu(parent, &handle, position)?;
                Ok(LiveEntry::Submenu {
                    key: target.key.clone(),
                    label: target.label.clone(),
                    enabled: target.enabled,
                    handle,
                    children,
                })
            }
            EntryKind::Separator => {
                let handle = backend.create_separator()?;
                backend.insert_separator(parent, &handle, position)?;
                Ok(LiveEntry::Separator { _handle: handle })
            }
            EntryKind::Section => {
                let id = alloc_id(next_id);
                let handle = backend.create_plain(&id, &target.label, false, None)?;
                backend.insert_plain(parent, &handle, position)?;
                Ok(LiveEntry::Section {
                    label: target.label.clone(),
                    handle,
                })
            }
        }
    }

    fn patch_entry_in_place<B: NativeMenuBackend>(
        backend: &mut B,
        live: &mut LiveEntry<B>,
        target: &TargetEntry,
        next_id: &mut u64,
        actions: &mut HashMap<String, Rc<dyn Fn()>>,
    ) -> Result<(), B::Error> {
        match live {
            LiveEntry::Plain {
                id,
                label,
                enabled,
                accelerator,
                handle,
                ..
            } => {
                if *label != target.label {
                    backend.set_plain_text(handle, &target.label);
                    *label = target.label.clone();
                }
                if *enabled != target.enabled {
                    backend.set_plain_enabled(handle, target.enabled);
                    *enabled = target.enabled;
                }
                if *accelerator != target.accelerator {
                    backend.set_plain_accelerator(handle, target.accelerator.as_ref())?;
                    *accelerator = target.accelerator.clone();
                }
                if let Some(ref action) = target.action {
                    actions.insert(id.clone(), Rc::clone(action));
                }
            }
            LiveEntry::Check {
                id,
                label,
                enabled,
                checked,
                accelerator,
                handle,
                ..
            } => {
                if *label != target.label {
                    backend.set_check_text(handle, &target.label);
                    *label = target.label.clone();
                }
                if *enabled != target.enabled {
                    backend.set_check_enabled(handle, target.enabled);
                    *enabled = target.enabled;
                }
                if *checked != target.checked {
                    backend.set_check_checked(handle, target.checked);
                    *checked = target.checked;
                }
                if *accelerator != target.accelerator {
                    backend.set_check_accelerator(handle, target.accelerator.as_ref())?;
                    *accelerator = target.accelerator.clone();
                }
                if let Some(ref action) = target.action {
                    actions.insert(id.clone(), Rc::clone(action));
                }
            }
            LiveEntry::Submenu {
                label,
                enabled,
                handle,
                children,
                ..
            } => {
                if *label != target.label {
                    backend.set_submenu_text(handle, &target.label);
                    *label = target.label.clone();
                }
                if *enabled != target.enabled {
                    backend.set_submenu_enabled(handle, target.enabled);
                    *enabled = target.enabled;
                }
                diff_entries(
                    backend,
                    handle,
                    children,
                    &target.children,
                    next_id,
                    actions,
                )?;
            }
            LiveEntry::Separator { .. } => {}
            LiveEntry::Section { label, handle } => {
                if *label != target.label {
                    backend.set_plain_text(handle, &target.label);
                    *label = target.label.clone();
                }
            }
        }
        Ok(())
    }
} // mod native_diff

#[cfg(any(target_os = "macos", test))]
pub(crate) use native_diff::{MenuBarDiffState, NativeMenuBackend};
#[cfg(test)]
pub(crate) use native_diff::{TopLevelRole, merge_standard_menus};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::{menu_bar_item, menu_item, menu_section, menu_separator};
    use std::cell::Cell;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Op {
        CreatePlain(String),
        CreateCheck(String, bool),
        CreateSubmenu(String),
        CreateSeparator,
        CreateStandardWindow,
        SetPlainText(String),
        SetPlainEnabled(bool),
        SetPlainAccelerator(Option<Shortcut>),
        SetCheckText(String),
        SetCheckEnabled(bool),
        SetCheckChecked(bool),
        SetCheckAccelerator(Option<Shortcut>),
        SetSubmenuText(String),
        SetSubmenuEnabled(bool),
        InsertPlain(usize),
        InsertCheck(usize),
        InsertSubmenu(usize),
        InsertSeparator(usize),
        RemoveAt(usize),
        InsertTopLevel(usize),
        RemoveTopLevelAt(usize),
        SetWindowsMenu,
        SetHelpMenu,
    }

    struct RecordingBackend {
        ops: Vec<Op>,
        next_handle: usize,
        can_clear_accel: bool,
    }

    impl Default for RecordingBackend {
        fn default() -> Self {
            Self {
                ops: Vec::new(),
                next_handle: 0,
                can_clear_accel: true,
            }
        }
    }

    impl RecordingBackend {
        fn clear(&mut self) {
            self.ops.clear();
        }
    }

    impl NativeMenuBackend for RecordingBackend {
        type SubmenuHandle = usize;
        type ItemHandle = usize;
        type CheckHandle = usize;
        type SeparatorHandle = usize;
        type Error = &'static str;

        fn can_clear_accelerator_in_place(&self) -> bool {
            self.can_clear_accel
        }

        fn create_plain(
            &mut self,
            _id: &str,
            label: &str,
            _enabled: bool,
            _accel: Option<&Shortcut>,
        ) -> Result<usize, &'static str> {
            self.next_handle += 1;
            self.ops.push(Op::CreatePlain(label.to_string()));
            Ok(self.next_handle)
        }

        fn create_check(
            &mut self,
            _id: &str,
            label: &str,
            _enabled: bool,
            checked: bool,
            _accel: Option<&Shortcut>,
        ) -> Result<usize, &'static str> {
            self.next_handle += 1;
            self.ops.push(Op::CreateCheck(label.to_string(), checked));
            Ok(self.next_handle)
        }

        fn create_submenu(&mut self, label: &str, _enabled: bool) -> Result<usize, &'static str> {
            self.next_handle += 1;
            self.ops.push(Op::CreateSubmenu(label.to_string()));
            Ok(self.next_handle)
        }

        fn create_separator(&mut self) -> Result<usize, &'static str> {
            self.next_handle += 1;
            self.ops.push(Op::CreateSeparator);
            Ok(self.next_handle)
        }

        fn create_standard_window_menu(&mut self) -> Result<usize, &'static str> {
            self.next_handle += 1;
            self.ops.push(Op::CreateStandardWindow);
            Ok(self.next_handle)
        }

        fn set_plain_text(&mut self, _item: &usize, label: &str) {
            self.ops.push(Op::SetPlainText(label.to_string()));
        }

        fn set_plain_enabled(&mut self, _item: &usize, enabled: bool) {
            self.ops.push(Op::SetPlainEnabled(enabled));
        }

        fn set_plain_accelerator(
            &mut self,
            _item: &usize,
            accel: Option<&Shortcut>,
        ) -> Result<(), &'static str> {
            self.ops.push(Op::SetPlainAccelerator(accel.cloned()));
            Ok(())
        }

        fn set_check_text(&mut self, _item: &usize, label: &str) {
            self.ops.push(Op::SetCheckText(label.to_string()));
        }

        fn set_check_enabled(&mut self, _item: &usize, enabled: bool) {
            self.ops.push(Op::SetCheckEnabled(enabled));
        }

        fn set_check_checked(&mut self, _item: &usize, checked: bool) {
            self.ops.push(Op::SetCheckChecked(checked));
        }

        fn set_check_accelerator(
            &mut self,
            _item: &usize,
            accel: Option<&Shortcut>,
        ) -> Result<(), &'static str> {
            self.ops.push(Op::SetCheckAccelerator(accel.cloned()));
            Ok(())
        }

        fn set_submenu_text(&mut self, _submenu: &usize, label: &str) {
            self.ops.push(Op::SetSubmenuText(label.to_string()));
        }

        fn set_submenu_enabled(&mut self, _submenu: &usize, enabled: bool) {
            self.ops.push(Op::SetSubmenuEnabled(enabled));
        }

        fn insert_plain(
            &mut self,
            _parent: &usize,
            _item: &usize,
            position: usize,
        ) -> Result<(), &'static str> {
            self.ops.push(Op::InsertPlain(position));
            Ok(())
        }

        fn insert_check(
            &mut self,
            _parent: &usize,
            _item: &usize,
            position: usize,
        ) -> Result<(), &'static str> {
            self.ops.push(Op::InsertCheck(position));
            Ok(())
        }

        fn insert_submenu(
            &mut self,
            _parent: &usize,
            _child: &usize,
            position: usize,
        ) -> Result<(), &'static str> {
            self.ops.push(Op::InsertSubmenu(position));
            Ok(())
        }

        fn insert_separator(
            &mut self,
            _parent: &usize,
            _sep: &usize,
            position: usize,
        ) -> Result<(), &'static str> {
            self.ops.push(Op::InsertSeparator(position));
            Ok(())
        }

        fn remove_at(&mut self, _parent: &usize, position: usize) {
            self.ops.push(Op::RemoveAt(position));
        }

        fn insert_top_level(
            &mut self,
            _submenu: &usize,
            position: usize,
        ) -> Result<(), &'static str> {
            self.ops.push(Op::InsertTopLevel(position));
            Ok(())
        }

        fn remove_top_level_at(&mut self, position: usize) {
            self.ops.push(Op::RemoveTopLevelAt(position));
        }

        fn set_as_windows_menu(&mut self, _submenu: &usize) {
            self.ops.push(Op::SetWindowsMenu);
        }

        fn set_as_help_menu(&mut self, _submenu: &usize) {
            self.ops.push(Op::SetHelpMenu);
        }
    }

    #[test]
    fn label_change_checkmark_toggle_and_noop_are_single_targeted_calls() {
        let mut backend = RecordingBackend::default();
        let mut state = MenuBarDiffState::new();

        let make_menus = |undo_label: &str, grid: bool| {
            vec![menu_bar_item(
                "Edit",
                vec![
                    menu_item(undo_label).shortcut(Shortcut::undo()).into(),
                    menu_separator(),
                    menu_section("Display"),
                    menu_item("Show Grid").checked(grid).into(),
                ],
            )]
        };

        state
            .sync(&mut backend, &make_menus("Undo", false))
            .unwrap();
        backend.clear();

        // Identical second sync produces zero backend mutations.
        state
            .sync(&mut backend, &make_menus("Undo", false))
            .unwrap();
        assert!(
            backend.ops.is_empty(),
            "expected no-op diff, got {:?}",
            backend.ops
        );

        // Label change ("Undo Typing") is one single set_text call.
        state
            .sync(&mut backend, &make_menus("Undo Typing", false))
            .unwrap();
        assert_eq!(backend.ops, vec![Op::SetPlainText("Undo Typing".into())]);
        backend.clear();

        // Flipping checkmark is one single set_checked call.
        state
            .sync(&mut backend, &make_menus("Undo Typing", true))
            .unwrap();
        assert_eq!(backend.ops, vec![Op::SetCheckChecked(true)]);
    }

    #[test]
    fn open_recent_keyed_list_prepends_with_single_insert() {
        let mut backend = RecordingBackend::default();
        let mut state = MenuBarDiffState::new();

        let make_menus = |recent: &[&str]| {
            let mut entries: Vec<MenuEntry> = recent
                .iter()
                .map(|path| menu_item(*path).key(*path).into())
                .collect();
            entries.push(menu_separator());
            entries.push(menu_item("Clear Recent").into());
            vec![menu_bar_item(
                "File",
                vec![menu_item("Open Recent").submenu(entries).into()],
            )]
        };

        state
            .sync(&mut backend, &make_menus(&["alpha.lumina", "beta.lumina"]))
            .unwrap();
        backend.clear();

        // Prepending "gamma.lumina" inserts at index 0 without touching alpha, beta, separator, or Clear Recent.
        state
            .sync(
                &mut backend,
                &make_menus(&["gamma.lumina", "alpha.lumina", "beta.lumina"]),
            )
            .unwrap();
        assert_eq!(
            backend.ops,
            vec![Op::CreatePlain("gamma.lumina".into()), Op::InsertPlain(0)]
        );
        backend.clear();

        // Deleting the middle item removes only index 1.
        state
            .sync(&mut backend, &make_menus(&["gamma.lumina", "beta.lumina"]))
            .unwrap();
        assert_eq!(backend.ops, vec![Op::RemoveAt(1)]);
    }

    #[test]
    fn kind_change_removes_and_reinserts_in_place() {
        let mut backend = RecordingBackend::default();
        let mut state = MenuBarDiffState::new();

        state
            .sync(
                &mut backend,
                &[menu_bar_item("View", vec![menu_item("Grid").into()])],
            )
            .unwrap();
        backend.clear();

        state
            .sync(
                &mut backend,
                &[menu_bar_item(
                    "View",
                    vec![menu_item("Grid").checked(true).into()],
                )],
            )
            .unwrap();
        assert_eq!(
            backend.ops,
            vec![
                Op::RemoveAt(0),
                Op::CreateCheck("Grid".into(), true),
                Op::InsertCheck(0),
            ]
        );
    }

    #[test]
    fn standard_menus_merge_without_duplicating_app_edit_or_window() {
        // Without Edit or Window: inserts Edit after File and Window before Help.
        let merged = merge_standard_menus(&[
            menu_bar_item("File", vec![]),
            menu_bar_item("View", vec![]),
            menu_bar_item("Help", vec![]),
        ]);
        let names: Vec<(&str, TopLevelRole)> =
            merged.iter().map(|m| (m.title.as_str(), m.role)).collect();
        assert_eq!(
            names,
            vec![
                ("File", TopLevelRole::Custom),
                ("Edit", TopLevelRole::Custom),
                ("View", TopLevelRole::Custom),
                ("Window", TopLevelRole::StandardWindow),
                ("Help", TopLevelRole::Help),
            ]
        );

        // With app-provided Edit and Window: no duplicates, Window gets NSApp role.
        let merged2 = merge_standard_menus(&[
            menu_bar_item("File", vec![]),
            menu_bar_item("Edit", vec![menu_item("Custom").into()]),
            menu_bar_item("Window", vec![menu_item("Tile").into()]),
        ]);
        let names2: Vec<(&str, TopLevelRole)> =
            merged2.iter().map(|m| (m.title.as_str(), m.role)).collect();
        assert_eq!(
            names2,
            vec![
                ("File", TopLevelRole::Custom),
                ("Edit", TopLevelRole::Custom),
                ("Window", TopLevelRole::Window),
            ]
        );
    }

    #[test]
    fn action_map_refreshes_closures_even_on_noop_diff() {
        let mut backend = RecordingBackend::default();
        let mut state = MenuBarDiffState::new();
        let seen = Rc::new(Cell::new(0u32));

        let s1 = seen.clone();
        state
            .sync(
                &mut backend,
                &[menu_bar_item(
                    "File",
                    vec![menu_item("Save").action(move || s1.set(1)).into()],
                )],
            )
            .unwrap();
        let id = state.entry_id(0, 0).expect("expected plain entry");
        backend.clear();

        // Sync again with identical visual metadata but a fresh closure.
        let s2 = seen.clone();
        state
            .sync(
                &mut backend,
                &[menu_bar_item(
                    "File",
                    vec![menu_item("Save").action(move || s2.set(2)).into()],
                )],
            )
            .unwrap();
        assert!(backend.ops.is_empty());
        state.action(&id).expect("action present")();
        assert_eq!(seen.get(), 2, "latest closure must run after refresh");
    }

    #[test]
    fn is_command_shortcut_excludes_typing_and_shift_letter_chords() {
        assert!(is_command_shortcut(&Shortcut::save()));
        assert!(is_command_shortcut(&Shortcut::new(
            Modifier::Ctrl,
            Key::Tab
        )));
        assert!(is_command_shortcut(&Shortcut::key_only(Key::F5)));
        assert!(!is_command_shortcut(&Shortcut::key_only(Key::Backspace)));
        assert!(!is_command_shortcut(&Shortcut::new(
            Modifier::Shift,
            Key::G
        )));
        assert!(!is_command_shortcut(&Shortcut::new(Modifier::Alt, Key::S)));
    }

    #[test]
    fn clearing_accelerator_replaces_item_when_backend_cannot_clear_in_place() {
        let mut backend = RecordingBackend {
            can_clear_accel: false,
            ..Default::default()
        };
        let mut state = MenuBarDiffState::new();

        let make = |sc: Option<Shortcut>| {
            vec![menu_bar_item(
                "View",
                vec![
                    menu_item("Before").into(),
                    menu_item("Design Lint").shortcut_opt(sc).into(),
                    menu_item("After").into(),
                ],
            )]
        };

        // Initial sync with Cmd+Shift+L.
        let orig = Shortcut::with_modifiers(vec![Modifier::Primary, Modifier::Shift], Key::L);
        state.sync(&mut backend, &make(Some(orig))).unwrap();
        backend.clear();

        // Rebind to Shift+8 (non-command shortcut -> native accelerator becomes None).
        // Because `can_clear_accel` is false (macOS muda 0.17), the diff must remove
        // and re-insert index 1 without touching sibling items 0 or 2.
        let shift_8 = Shortcut::new(Modifier::Shift, Key::Num8);
        state.sync(&mut backend, &make(Some(shift_8))).unwrap();
        assert_eq!(
            backend.ops,
            vec![
                Op::RemoveAt(1),
                Op::CreatePlain("Design Lint".to_string()),
                Op::InsertPlain(1),
            ]
        );
        backend.clear();

        // Subsequent rebind to a command shortcut (Cmd+8) patches in place.
        let cmd_8 = Shortcut::new(Modifier::Primary, Key::Num8);
        state
            .sync(&mut backend, &make(Some(cmd_8.clone())))
            .unwrap();
        assert_eq!(
            backend.ops,
            vec![Op::SetPlainAccelerator(Some(cmd_8.normalized()))]
        );
    }
}
