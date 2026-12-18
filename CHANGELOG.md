# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2026-12-18

### Added
- **Auto-measured variable-height virtualized lists (`RowExtent::Estimated(f32)`):** rows lay out at their natural height without clipping, cache measured heights per `ListItem::id` in an O(log n) Fenwick tree, invalidate cached heights on viewport width changes, converge `scroll_to_index` jumps onto unmeasured rows, and compensate the scroll offset on the same frame so visible rows stay pixel-stationary when scrolling upward (works on both `virtual_list` and `list_view`). Added `VirtualListState::invalidate_measured_heights()`.
- **Reactive toolkit integration:** wired `Owner` cleanup scopes into `component()`, async `Resource` task draining and wakeups into `AppRunner` and `HeadlessSession`, forwarded `lumina-engine`'s `macros` feature by default, and re-exported `Store`, `#[derive(Store)]`, `LinkedSignal`, `Owner`, `Resource`, `untrack`, and `on_cleanup` at crate root and in `prelude`.
- **`MainThreadSender::bind(&signal) -> SignalSender<T>`:** `Clone + Send` handle for updating any `Signal<T>` (including non-`PartialEq` types) from background threads with automatic cleanup on drop.
- **Mouse multi-click text selection:** double-click word selection (with word-by-word drag and jitter tolerance), triple-click line/all selection (with line-by-line drag in `text_area`), Shift + multi-click extension, and password-mask boundary protection across `text_input`, `text_area`, and `number_input`.

### Fixed
- Uncontrolled `split_view`, `list_detail`, and `sidebar_layout` dividers now persist their dragged width across rebuilds and `Compact <-> Regular` breakpoint transitions via frame-GC'd internal state instead of snapping back to their initial width.
- Prevented oversized rows (taller than the viewport) from ping-ponging in `VirtualListState::scroll_to_index`.
- Fixed the `AppContext::main_thread_sender()` doctest to use `MainThreadSender::bind` instead of moving a non-`Send` `Signal` across threads.

## [0.1.0] - 2026-12-17

### Added
- Reactive widget toolkit built on `lumina-engine` (`#![forbid(unsafe_code)]`, panic-free library lints, AccessKit + web ARIA accessibility, full IME support).
- Core interactive widgets: buttons, toggles, checkboxes, radios, sliders, text inputs, multiline text areas, password fields, number inputs, color pickers/swatches, selects, tabs, segmented controls, progress indicators, spinners, alerts, badges, breadcrumbs, disclosure groups, lists, virtualized lists, trees, tables, split views, scroll views, toolbars, status bars, menus, menu bars, drag-and-drop, rotatable wrappers, and rich labels.
- Touch text-selection handles, magnifier loupe, and floating edit toolbar gated on touch input.
- Overlay and navigation stack: modals, sheets, drawers, fullscreen covers, popovers, tooltips, context menus, toast host, and animated `NavigationStack` transitions with gesture dismissal.
- Theme system with design tokens (`ThemeColors`, `SpacingScale`, `RadiusScale`, `TextTier`, `ControlSize`), live system preference following, JSON/TOML theme configs (`serde`), and built-in themes (Default, Glass, Frosted, Obsidian, Solstice, Ember, Aqua, Vista, Win11, Breeze, Adwaita, High Contrast).
- Cross-platform `App` runner supporting desktop (including native macOS App menu via `muda`), WASM/WebGPU, headless scripted capture (`headless` feature), and live DevTools/MCP inspection (`devtools` feature).
