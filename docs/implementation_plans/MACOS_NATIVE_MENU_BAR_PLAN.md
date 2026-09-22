# macOS Native Menu Bar Plan

**Status: PLANNED, not started.** Start when a Lumina app ships on macOS; the
Glass Workshop on the Mac is the likely first one. Until then Mac apps get
winit's default application menu and nothing else.

## Scope

A native menu bar on **macOS only**. Windows and Linux keep lumina-ui's drawn
`MenuBar`, and no native bar is planned for them (decided 2026-09-22).

- **Why macOS needs one.** Mac users look for an app's commands in the
  screen-top menu bar: the app menu, Edit, Window, Help and its search field.
  A menu drawn inside the window does not replace it, and an app with only
  winit's default menu (Services, Hide, Hide Others, Show All, Quit) looks
  unfinished.
- **Why Windows and Linux don't.** On both, a menu bar is part of the window,
  so the drawn `MenuBar` already covers it and can match the app's look, which
  is what lumina User Story 2 (Marcus) wants anyway. Attaching a native bar on
  Windows would also need a split crate for muda's `unsafe fn init_for_hwnd`,
  and Linux has no native bar that works with winit (lumina
  `docs/analyses/UNSAFE_BOUNDARY.md`, *Native menu bar*).

The user this serves is Marcus, the indie desktop-tool developer in lumina
`docs/reference/user_stories.md` User Story 2.

## History

lumina had an `AppMenuBar` over muda (`src/platform/desktop/menu.rs`). It was
removed in lumina `3927cb27` (2026-09-21): it had no callers, its Windows arm
never compiled, and its Linux arm attached nothing. Its macOS arm
(`init_for_nsapp`) was safe. The removed file is still the reference for the
`Shortcut` to muda `Accelerator` mapping.

## Design

- **One menu description.** The app describes its menus once, as
  `Vec<MenuBarItem>`. On macOS the runner installs them as the native bar; on
  other platforms the app places `menu_bar(items)` in its view as it does
  today. The app never writes a second, native-only menu definition.
- **Lives in lumina-ui.** `MenuBarItem`, `MenuEntry` and `MenuItem` are
  lumina-ui types, and the runner (`src/app.rs`) owns the event loop, so the
  translation and the event polling sit next to them. muda becomes a
  `cfg(target_os = "macos")` dependency behind the `desktop` feature; it
  already reaches the tree through lumina's `tray-icon`.
- **No `unsafe`.** Only muda's safe API: `Menu::init_for_nsapp`, `MenuEvent`.
- **Mapping.**
  - `MenuItem` label, shortcut, disabled → muda `MenuItem`.
  - `checked` → `CheckMenuItem`.
  - `submenu` → `Submenu`.
  - `Separator` → `PredefinedMenuItem::separator()`.
  - `Section` → a disabled item: NSMenu has section headers only from macOS 14,
    and muda does not expose them.
  - Icons are dropped: Mac menu-bar menus rarely show them.
- **Actions.** muda reports clicks as `MenuEvent { id }` on a channel. The
  runner keeps an id → `Rc<dyn Fn()>` map (main thread only, so `Rc` is fine)
  and drains the channel each loop iteration, calling the item's `action`.
- **Standard menus.** The first submenu becomes the app menu on macOS. lumina-ui
  supplies the app menu (About, Services, Hide, Hide Others, Show All, Quit),
  Edit (Undo, Redo, Cut, Copy, Paste, Select All) and Window (Minimize, Zoom)
  from muda's predefined items, and merges the app's own `MenuBarItem`s in
  between.

## Open questions

- **Shortcut double dispatch.** An NSMenu key equivalent takes the keystroke
  before the window sees it, while lumina-ui fires shortcuts through
  `ShortcutRegistry`. On macOS a shortcut that appears on a native item must
  fire once. Recommendation: the native item's action is the dispatch path, and
  the registry skips shortcuts the native bar owns. Verify which side actually
  receives the key first before building on it.
- **Live state.** `checked` and `disabled` change at run time. Either rebuild
  the muda menu on change, or keep handles and call `set_checked` /
  `set_enabled`. Handles are cheaper, but they need the item's identity to
  survive a rebuild of the view tree.
- **Edit menu and text fields.** The predefined Cut/Copy/Paste send AppKit
  selectors to the responder chain, which lumina-ui's text inputs are not part
  of. Either route them to the focused lumina-ui input, or use plain items that
  dispatch through the `ShortcutRegistry` path.
- **When to attach.** `init_for_nsapp` needs `NSApp` running. Attach in the
  runner's first `resumed`, and disable winit's default menu
  (`EventLoopBuilderExtMacOS::with_default_menu(false)`) so the two never
  swap.

## Done when

- A lumina-ui app on macOS shows its `MenuBarItem`s in the screen-top bar,
  with the standard app, Edit and Window menus.
- Clicking an item and pressing its shortcut each run the action exactly once.
- A `checked` or `disabled` change shows in the open native menu.
- Windows and Linux builds are unchanged: no muda in their dependency tree
  beyond `tray-icon`'s.
- `unsafe_code = "forbid"` still holds.
