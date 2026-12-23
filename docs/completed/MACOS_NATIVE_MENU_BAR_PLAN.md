# macOS Native Menu Bar Plan

**Status: IMPLEMENTED (2026-12-23).** Shipped across `lumina` (`StandardCommand`, `View::on_command`, `ViewTree::handle_command`, `Renderer::dispatch_command`), `lumina-ui` (`AppBuilder::menu_bar`, `MenuBarStyle::{Platform, Drawn}`, `AppBuilder::on_command`, `dispatch_command`, `MenuItem::key`, `edit_menu()`, reactive `muda` diff, unified menu shortcuts, widget command handlers, `HeadlessSession` and `TestHarness` support), and `lumina-builder` (dogfood adoption).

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
- **Mac apps can choose the drawn bar.** Some designs make their own menu
  bar, fully themed, the way people use the app, and they must not be forced
  into the native one. The builder takes a style:

  ```rust
  app("Synth")
      .menu_bar(|ctx| menus)
      .menu_bar_style(MenuBarStyle::Drawn) // default: MenuBarStyle::Platform
  ```

  - `Platform` (default): native on macOS, drawn elsewhere.
  - `Drawn`: the runner draws the bar above the view on every platform,
    macOS included. winit's default application menu stays in the
    screen-top bar, so About, Hide, Quit and ⌘Q keep working. No native menu
    claims key equivalents; menu shortcuts dispatch through the runner
    (*Shortcuts*, below).
  - Native is the default because it is what a Mac user expects from an app
    that does nothing special; the drawn bar is one documented line, not a
    workaround.
- **Reactive, like `.build`.** Mac menus change while the app runs: Undo and
  Redo name the last action ("Undo Typing"), toggles flip their label ("Show
  Sidebar" / "Hide Sidebar", "Enter Full Screen" / "Exit Full Screen"), Open
  Recent is a list that grows, and pro apps change a menu's contents with the
  mode. AppKit itself works these out when a menu is needed
  (`validateMenuItem:`, `menuNeedsUpdate:`). So the runner runs the
  `.menu_bar` closure inside an `Effect`, as it runs `.build`: any signal the
  closure reads re-runs it. Apps read signals in the closure and pass plain
  values (`.checked(show_grid.get())`), the same way they write views; there
  is no menu-only signal API.
- **Information flows one way.** The app's `MenuBarItem`s are the only source
  of truth; the native menu is a copy and never holds state of its own.
  Structure flows down (app → runner → muda → NSMenu); clicks flow back up
  only as calls to the item's own `action` closure.
- **Lives in lumina-ui.** `MenuBarItem`, `MenuEntry` and `MenuItem` are
  lumina-ui types, and the runner (`src/app.rs`) owns the event loop, so the
  translation and the event polling sit next to them. muda becomes a
  `cfg(target_os = "macos")` dependency (0.20, the latest as of 2026-09-22)
  behind the `desktop` feature. lumina's `tray-icon` 0.21 pulls muda 0.17;
  bumping it to 0.25, which requires muda 0.20, keeps one muda in the tree.
- **No `unsafe`.** Only muda's safe API: `Menu::init_for_nsapp`, `MenuEvent`.
- **Mapping.**
  - `MenuItem` label, shortcut, disabled → muda `MenuItem`.
  - `checked` → `CheckMenuItem`.
  - `submenu` → `Submenu`.
  - `Separator` → `PredefinedMenuItem::separator()`.
  - `Section` → a disabled item: NSMenu has section headers only from macOS 14,
    and muda does not expose them.
  - Icons are dropped: Mac menu-bar menus rarely show them.
  - Option-key alternates ("Close" becoming "Close All") are not expressible:
    muda 0.20 has no alternate items and nothing upstream adds them
    (2026-09-22). A documented gap until muda or a crate of ours covers it.
- **Actions.** muda reports clicks as `MenuEvent { id }` on a channel. The
  runner keeps an id → `Rc<dyn Fn()>` map (main thread only, so `Rc` is fine)
  and drains the channel each loop iteration, calling the item's `action`.
- **Diff, don't rebuild.** Each run of the closure yields a new
  `Vec<MenuBarItem>`. On macOS the runner compares it with the previous run
  and applies the smallest set of muda calls, so one flipped checkmark is one
  `set_checked`, never a rebuilt menu. muda 0.20 has what this needs:
  `set_text`, `set_enabled`, `set_checked` and `set_accelerator` on items;
  `insert`, `remove`, `remove_at` and `append` on submenus.
  - Items match by position within their submenu, so a changed label updates
    the existing item in place.
  - `MenuItem` gains an optional `.key(..)` for lists whose entries move or
    come and go (Open Recent); keyed items match by key.
  - An item whose kind changes (plain to checkable, item to submenu) is
    removed and re-inserted, since muda has no in-place conversion.
  - The id → action map is refreshed on every run, since each run produces
    new closures.
  - On Windows and Linux the drawn bar is a view and re-renders; nothing
    extra.
  - Push, not pull: muda 0.20 installs an `NSMenuDelegate` but exposes no
    menu-will-open callback (none upstream either, 2026-09-22), so the menu is
    kept current as signals change instead of being asked when it opens. The
    result is the same; only an item whose state is expensive to compute
    would pay for it on every change.
- **Shortcuts.** A menu item's `.shortcut(..)` is a binding, not a label, on
  every platform: `menu_item("Save").shortcut(save).action(..)` makes ⌘S /
  Ctrl+S run that action. Today it is only a label, and the key works only if
  the app also registers it with `AppBuilder::shortcut`.
  - Measured on macOS (winit 0.30.13, muda 0.20.0, 2026-09-22; synthetic key
    events posted through `postEvent`, the same `sendEvent:` path real
    keystrokes take): a native item's key equivalent takes the key press
    before the window sees it. winit delivers only the release, and muda
    reports the click. A disabled item takes the press too and nothing fires.
    A ⌘-key with no item reaches winit as press and release.
    `ShortcutRegistry` dispatches on presses only (`src/app.rs`), so a
    shortcut cannot fire twice; the risk is a key that behaves differently
    per platform.
  - Who dispatches: under `MenuBarStyle::Platform` on macOS, the native menu.
    Under `Drawn`, and on Windows and Linux, the runner registers the
    shortcuts of the latest `.menu_bar` run and calls the item's action.
  - A disabled item's shortcut does nothing, on every platform.
  - Menu shortcuts fire while a text widget has focus (⌘S saves while
    typing), as Mac menus and Windows accelerators do, unlike non-global
    `AppBuilder::shortcut` entries, which a focused text widget suppresses.
  - Where the runner dispatches (`Drawn`, Windows, Linux), keys reach the
    view tree first, as today, and a menu shortcut does not fire for a key
    the tree consumed. A text field consumes Ctrl+C and copies; the Edit
    menu's Copy must not run a second time. A text field does not consume
    ⌘S, so Save still fires while typing.
  - The same shortcut on a menu item and in `AppBuilder::shortcut` /
    `global_shortcut`: the menu item wins on every platform, since it wins on
    the Mac regardless, and the runner logs a warning naming both.
  - Registry shortcuts on no menu item are unchanged.
  - A `menu_bar(items)` placed in a view by hand keeps label-only shortcuts;
    only menus given to `AppBuilder::menu_bar` bind them.
  - `on_key_event` callbacks see a release with no press for a key the native
    menu took; documented on `on_key_event`.
- **Edit commands go to the focused view.** Today editing is key handling:
  `TextInput`, `TextArea` and `NumberInput` map chords to a `TextEditAction`
  in `on_key_down` (`lumina::text::match_text_edit_action`) and consume the
  key; `Table` and `List` handle ⌘A the same way. A native Edit menu takes
  those keys first (*Shortcuts*), and muda's predefined Edit items send
  AppKit's `copy:` / `paste:` / `undo:` to the first responder, which
  winit's view does not implement (it answers only `doCommandBySelector:`,
  for IME); making it answer needs Objective-C `unsafe`. So edit commands
  follow the Mac's responder model in our own tree:
  - lumina gains `StandardCommand { Undo, Redo, Cut, Copy, Paste, SelectAll }`
    (not `EditCommand`, which names lumina's undo-stack trait) and
    `View::on_command(|cmd| EventResult)`. The tree offers a command to the
    focused view, then bubbles it to its ancestors, as it does keys.
  - The text widgets handle commands through their existing
    `apply_*_edit_action` functions; `Table` and `List` handle `SelectAll`.
    Their key handlers stay.
  - The app is the end of the chain: `AppBuilder::on_command(|cmd| bool)`
    receives any command no view consumed. Document-level undo goes there,
    so Undo in a focused text field undoes typing and Undo with no field
    focused undoes the document, as on the Mac.
  - lumina-ui ships `edit_menu()`, a `MenuBarItem` of plain items (not muda's
    predefined ones) whose actions send their command down the chain.
  - Native bar: ⌘C reaches the menu, and the runner sends `Copy` to the
    focused view. Drawn bar and Windows/Linux: the key reaches the tree
    first and the text field copies; the menu shortcut does not fire for the
    consumed key (*Shortcuts*). Either way the same widget does the copy.
  - Deviation from the Mac: Edit items are always enabled, and a command
    nothing handles does nothing. Mac menus grey out Copy with no selection
    and Paste with an empty clipboard; that needs a `can_perform(cmd)` query
    backed by signals on the widgets, a follow-up.
- **Attaching.** Under `MenuBarStyle::Platform` the runner builds the
  event loop with `EventLoopBuilderExtMacOS::with_default_menu(false)` and
  calls `init_for_nsapp` in the first `resumed`, after the window and
  `AppContext` exist, keeping the muda `Menu` for the app's lifetime. Under
  `Drawn` winit's default menu stays and nothing is attached. Measured on
  macOS (winit 0.30.13, muda 0.20.0, 2026-09-22), reading `NSApp.mainMenu`
  back:
  - winit installs its default menu at launch, before the first `resumed`.
  - Attaching before `run_app` works only with the default menu off; with it
    on, winit's menu replaces ours at launch and ours is gone.
  - Attaching in `resumed` replaces winit's menu either way. With the default
    menu off there is no main menu until then, so the bar never shows winit's
    menu and swaps; that is why `Platform` turns it off.
  - `resumed` rather than before `run_app` because the `.menu_bar` closure
    takes the `AppContext`, which exists only once the window does. `resumed`
    can fire more than once on some platforms, so attach only on the first.
- **Standard menus.** The first submenu becomes the app menu on macOS. lumina-ui
  supplies the app menu (About, Services, Hide, Hide Others, Show All from
  muda's predefined items, plus a **custom `MenuItem` for Quit bound to `⌘Q`**
  routing through `request_close()` — not `PredefinedMenuItem::quit`, which
  sends `terminate:` and bypasses `on_close`) and Window (Minimize, Zoom) from
  muda's predefined items, Edit from `edit_menu()`, and merges the app's own
  `MenuBarItem`s in between. The Window and Help submenus are registered with
  `set_as_windows_menu_for_nsapp` / `set_as_help_menu_for_nsapp`, so AppKit
  lists open windows and adds the Help search field itself.

## Done when

- An app declares its menus once with `AppBuilder::menu_bar` and writes no
  platform branch.
- A label change ("Undo Typing"), a checkmark and an Open Recent list that
  grows all show in the native menu, each applied as a targeted muda call
  (checked in a test that counts the calls).
- A lumina-ui app on macOS shows its `MenuBarItem`s in the screen-top bar,
  with the standard app, Edit and Window menus.
- Clicking an item and pressing its shortcut each run the action exactly once,
  under both styles and on every platform; a disabled item's shortcut runs
  nothing; a shortcut on both a menu item and `AppBuilder::shortcut` runs the
  menu item's action and logs a warning.
- With the native Edit menu installed on macOS, copy, paste and undo work in
  a focused text input, ⌘A selects all in a focused table or list, and Undo
  with no text field focused reaches `AppBuilder::on_command`.
- On Windows and Linux, Ctrl+C in a focused text field copies once with the
  Edit menu installed.
- With `MenuBarStyle::Drawn` a macOS app shows the drawn bar in its window,
  only winit's default application menu in the screen-top bar, and each
  shortcut fires once.
- A change shows the next time the native menu opens. While a menu is open
  AppKit runs its own tracking loop and winit's loop is paused, so a change made then is expected to land after
  it closes; verify this rather than assume it.
- Windows and Linux builds are unchanged: no muda in their dependency tree
  beyond `tray-icon`'s.
- `unsafe_code = "forbid"` still holds.
