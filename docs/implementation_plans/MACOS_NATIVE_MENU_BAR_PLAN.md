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

- **One menu description, handed to the runner.** Today a menu bar is a
  widget inside the view `.build` returns, so the runner never sees its items,
  and an app would need its own `cfg(target_os = "macos")` to avoid drawing a
  second bar on the Mac. Instead the app gives its menus to the builder:

  ```rust
  app("Synth")
      .menu_bar(|ctx| vec![file_menu, edit_menu, view_menu])
      .build(|ctx| root_view(ctx))
  ```

  The runner decides where they go. On macOS it installs them as the native
  bar and the view gets no drawn bar. On Windows and Linux it places the drawn
  `menu_bar(items)` above the view `.build` returns. The app writes no
  platform branch and no second menu definition. Placing `menu_bar(items)` in
  a view by hand stays supported for apps that want the drawn bar everywhere.
- **Built once, outside the build effect.** The runner calls the `.menu_bar`
  closure once at startup, not inside the build effect, so reads in it
  subscribe to nothing and a rebuild of the view never rebuilds the native
  menu. The menu's structure (which items exist, their labels, shortcuts and
  actions) is fixed for the app's lifetime; state that changes reaches it
  through signals (*Live state*, below).
- **Information flows one way.** The app's `MenuBarItem`s are the only source
  of truth; the native menu is a copy and never holds state of its own.
  Structure flows down (app → runner → muda → NSMenu); clicks flow back up
  only as calls to the item's own `action` closure.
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
- **Live state.** `MenuItem` gains `checked_signal(&Signal<bool>)` and
  `disabled_signal(&Signal<bool>)`, named like `AppBuilder::background_signal`
  and `Menu::selected_signal`; `checked(bool)` and `disabled(bool)` stay for
  state that never changes.
  - macOS: while translating, the runner creates one `Effect` per bound item,
    `Effect::new(move || item.set_checked(sig.get()))` (and `set_enabled` for
    `disabled`), and keeps the effects for the app's lifetime. An effect runs
    once on creation, which sets the starting state, then again on each
    change. `Signal` is `Rc`-based and effects run synchronously inside
    `set()`, so every muda call lands on the main thread, as muda requires on
    macOS.
  - Windows and Linux: the drawn menu reads `sig.get()` while it is built, so
    the build effect tracks the signal and redraws; nothing extra.
  - Rejected: re-running the `.menu_bar` closure in an effect and rebuilding
    the whole native menu on any change. One checkmark would discard every
    muda item and the id → action map.
  - Only on/off state is live. A changing label (a recent-files list, "Undo
    Typing") is out of scope; a `label_signal` over muda's `set_text` would
    follow the same pattern, and adding or removing items would be separate
    work. Neither is built until an app needs it.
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
- **Edit menu and text fields.** The predefined Cut/Copy/Paste send AppKit
  selectors to the responder chain, which lumina-ui's text inputs are not part
  of. Either route them to the focused lumina-ui input, or use plain items that
  dispatch through the `ShortcutRegistry` path.
- **When to attach.** `init_for_nsapp` needs `NSApp` running. Attach in the
  runner's first `resumed`, and disable winit's default menu
  (`EventLoopBuilderExtMacOS::with_default_menu(false)`) so the two never
  swap.

## Done when

- An app declares its menus once with `AppBuilder::menu_bar` and writes no
  platform branch.
- A lumina-ui app on macOS shows its `MenuBarItem`s in the screen-top bar,
  with the standard app, Edit and Window menus.
- Clicking an item and pressing its shortcut each run the action exactly once.
- A `checked_signal` or `disabled_signal` change shows the next time the
  native menu opens. While a menu is open AppKit runs its own tracking loop
  and winit's loop is paused, so a change made then is expected to land after
  it closes; verify this rather than assume it.
- Windows and Linux builds are unchanged: no muda in their dependency tree
  beyond `tray-icon`'s.
- `unsafe_code = "forbid"` still holds.
