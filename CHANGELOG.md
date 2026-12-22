# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0] - 2026-12-22

### Breaking
- **Upgraded `wgpu` from `30.0.1` to `31.0.1`** in lockstep with `lumina-engine` `0.3`.
- **Adapted to `lumina-engine` `0.3` core API hygiene:** updated `Color` linear field accesses to explicit `alpha()` / `to_linear_rgba()` / `linear_{r,g,b}()` accessors, updated `devtools` feature wiring to enable `lumina/{devtools,debug-overlay,png}` directly (retiring `lumina/devtools-server`), and adapted label/alert tests to CSS-inherited `View::text_color`.
- **Adapted to unified `Frame::animated_view_tree` / `interpolation_alpha`:** updated `AppRunner`, headless runner, GPU test harness, and widget tests from the removed `animated_clipped_view_tree` / `render_clipped_view_tree` verbs to `.interpolation_alpha(alpha).animated_view_tree(tree)`.

### Added
- **Transparent & borderless window support (`AppBuilder::{transparent, decorations, window_attributes}`, `lumina_ui::{drag_window, set_window_decorations}`):** configures transparent swapchains (`WindowAttributes::with_transparent` + `lumina::RendererConfig::transparent`, defaulting unset backgrounds to `Color::TRANSPARENT`), native chrome-free borderless windows (`decorations(false)`), full `WindowAttributes` customization (`WindowLevel::AlwaysOnTop`, macOS `with_has_shadow(false)`, etc.), and live desktop `drag_window()` / `set_window_decorations(bool)` helpers for Raycast-style floating HUDs, showcased in `examples/transparent_hud_demo.rs`.
- **Built-in binary trace flight recorder & 5-lens `TraceScopePanel` (`trace-capture` and `trace-viewer` opt-in features):**
  - `trace-capture` installs `lumina-devtools`'s zero-WS `TraceRingLayer` alongside the default `WARN` stdout filter in `App::run()`, enters the canonical `lumina.frame` root span per redraw, captures periodic layout wireframe keyframes, and adds composable workflow hooks: `AppBuilder::{trace_ring_mb, trace_config, trace_recorder, trace_hotkey}` (bring-your-own `tracing_subscriber` + remappable `ACTION_TRACE_SCOPE`), `AppContext::trace_recorder()` / `SetupContext::trace_recorder()`, and `LUMINA_TRACE_OUT` dump support with zero release-binary impact when disabled.
  - `trace-viewer` adds the reusable, split-pane `lumina_ui::tools::TraceScopePanel` (Frame Filmstrip + Anomaly/Marker Pins, CPU/GPU Flamegraph with rolling-median & A/B baseline ghost diff + **Hotspots (All Frames)** view + live span filter, Spatial Wireframe Heatmap, State-Machine & Custom `lumina.swimlane` / `Markers` Swimlanes, and Resource/Batching + custom `lumina.counter` counters), `TraceScopeConfig` lens visibility/redaction/analyzer customization, `AppBuilder::{trace_scope_config, trace_scope_callbacks}`, privacy-redacted Save/Export toggle, and a freeze-first in-app overlay so downstream apps can inspect captured frames—including their own `tracing` spans—without observer-effect distortion or external tools.
- **Fixed `SegmentedControl` keyboard navigation (`src/widgets/segmented_control.rs`):** synced focus onto the active segment via `register_post_build` (matching `tabs`) and tracked live selection across rapid controlled arrow-key stepping so Left/Right no longer stick or skip items.

### Fixed
- **Translucent `SegmentedControl` track under `GlassTheme` (`src/widgets/segmented_control.rs`):** resolved `SegmentedThemeColors::track_bg` from `text_input().background` (falling back to `colors.surface`) when `colors.surface.alpha() < 1.0`, instead of painting the opaque fallback `colors.background` over glass surfaces.

## [0.2.2] - 2026-12-21

### Added
- **iOS target support & Simulator form demo (`examples/form_demo_ios/`):** gated desktop-only runner/clipboard/file-dialog paths off `target_os = "ios"`, registered Lumina's `UIScene` lifecycle bridge in `AppBuilder::run()`, let UIKit own the root window bounds on iOS, logged renderer startup/resume errors cleanly, and added `examples/form_demo_ios/` with `run_sim.sh` and an automated 11-check XCUITest touch/scroll/IME verification harness (`run_sim_test.sh`, `uitests/`).

### Fixed
- **Unique, `a11y_hidden` overscroll glow keys in `scroll_view` (`src/widgets/scroll_view.rs`):** scoped overscroll glow child views under `{glow_key}-{top,bottom,left,right}` and marked the decorative glow overlay `a11y_hidden(true)`, preventing duplicate `"glow-*"` view keys when multiple scroll views glow simultaneously.
- **Evict unmounted `scroll_view` containers from `scroll_registry` (`src/scroll_registry.rs`, `src/component.rs`):** synchronized `scroll_registry::CONTAINERS` with `component::sync_with_tree` (on tree installs, partial patches, and runner teardown) and `component::sync_overlay_components` (on overlay close) so dynamically keyed scroll containers are dropped on unmount instead of accumulating and ticking physics indefinitely.
- **Reactive `safe_area_insets()` signal & pre-layout sync (`src/lib.rs`, `src/app.rs`):** backed `safe_area_insets()` with a deduplicating reactive `Signal<SafeAreaInsets>` and synced `renderer.safe_area_insets()` before layout so mobile keyboard appearance/dismissal and rotation update `page()` bottom padding on the same frame without leaving stale keyboard space behind after dismiss.
- **Idle-gap timer bleed in `AppRunner` (`src/app.rs`):** flush `last_timer_tick` to `now` (ticking any already-active timers first) before `dispatch_to_tree` runs on input events so a newly scheduled timer (touch long-press, hover delay, password echo) never inherits the idle sleep elapsed before the event arrived.
- **Deferred touch focus alignment (`text_input`, `text_area`, `number_input`):** read `focused_signal().get_untracked()` on `PointerType::Touch` press so caret-tap edit-toolbar detection matches deferred touch focus.
- **Automated Android Emulator behavioral suite (`scripts/android_emu_test.py`):** added an 11-check `adb` behavioral and adversarial touch/IME test script covering scroll-over-input, real Gboard key tap, Back dismissal, re-tap re-summon, outside blur, read-only fields, and background/resume lifecycle.

## [0.2.1] - 2026-12-21

### Added
- **Public test harness (`lumina_ui::testing`):**
  - Added the lean CPU-only `test-harness` feature (depends only on `default-fonts`, with zero `app-runner`/desktop/SVG/Markdown dependencies) exposing `TestHarness`, `TestConfig`, `TestError`, `QueryTarget`, `NodeSnapshot`, AccessKit-first queries (`by_label`, `by_role`, `by_role_and_label`, `by_key`, `by_text`, `by_id`), occlusion-checked pointer/keyboard/IME/scroll/resize dispatch (`NotHittable` on covered or modal-blocked targets), deterministic 240 Hz virtual clock stepping + `run_until_idle` async/reactive convergence, `TestHarness::from_app`, and RAII thread-local restoration on `Drop`.
  - Added CPU motion-continuity recording (`TestHarness::record_continuity`, `TestHarness::record_continuity_sequence`, `ContinuityStep`, `TestError::Continuity`, re-exported `ContinuityPolicy` / `ContinuityReport` / `ContinuityViolation` / `MotionStall` / `UnsettledRegion`) and a blocking `tests/motion_continuity.rs` CI suite covering Drawer, Modal, DisclosureGroup/Collapsible, Tabs, Toast, SplitView drag, reduced motion, and negative mutation checks.
  - Added the opt-in `test-harness-gpu` feature extending `TestHarness` with offscreen GPU rendering (`new_gpu`, `from_view_gpu`, `from_app_gpu`, `render`, `RenderedFrame`), `FidelityReport` drop checking (`allow_dropped`), same-run reftests (`compare_renders`), and render-review capture (`capture_for_review`) without pulling `example-scenes`.
- **Deterministic allocation & virtualization complexity CI gates (`alloc_budgets`, `complexity_budgets`):** added blocking CPU integration tests (`tests/alloc_budgets.rs` via zero-`unsafe` `dhat`, and `tests/complexity_budgets.rs`) pinning 0-allocation idle `TestHarness::step_frames`, `O(1)` scroll-tick allocations across 200 vs. 10,000 `virtual_list` rows, `O(visible_rows)` materialization and quad invariance across 200 vs. 50,000 rows for `virtual_list`, `table`, and virtualized `tree_view`, and zero-rebuild idle quiescence.
- **Stateful `proptest` suites (`proptest_text_edit`, `proptest_reactive_seams`):** added blocking CPU property tests driving randomized Unicode/CJK/RTL/combining/ZWJ/control-char text edits, IME preedit/commit/cancel, wrap resizes, password masking (verifying zero AccessKit plaintext leaks and swallowed Copy/Cut), `NumberInput` finiteness/clamping, `UndoManager`/`TextField` history bounds, and `component()` + `Modal`/`Popover` + focus/pointer churn (configurable via `PROPTEST_CASES`).
- **Markdown & theme fuzz target + stable corpus replay (`fuzz/fuzz_targets/fuzz_markdown_and_theme.rs`, `tests/fuzz_corpus_replay.rs`, `.github/workflows/fuzz.yml`):** isolated `cargo-fuzz` target (excluded from crates.io tarballs) exercising `markdown(...)` and `ThemeConfig::{from_toml, from_json}`, checked-in seed corpus replayed on stable CI, and nightly ASan fuzz workflow.

### Changed
- Forwarded `lumina-devtools?/gpu-profiler` from the `profiler` feature so `--features devtools` alone no longer pulls `wgpu-profiler` or runs per-frame GPU timestamp queries, while `--features devtools,profiler` continues to stream full GPU + CPU timings over DevTools/MCP.

### Fixed
- **Multi-byte UTF-8 and CRLF vertical caret movement in `TextArea` (`cursor_up_logical` / `cursor_down_logical`):** switched logical Up/Down column preservation from raw UTF-8 byte offsets to extended grapheme cluster counts (and CRLF-aware line advancement), preventing `Up`/`Down` across emoji or combining sequences from landing mid-UTF-8 codepoint or splitting `\r\n`.
- **Modal entrance continuity:** switched `Presentation::Modal`'s entry transition in `StandardResolver` from `ViewTransition::modal(0.97, 0.4)` to `ViewTransition::scale_and_fade(0.97)` (keeping `.initial_velocity(3.0)`), eliminating the frame-1 0% → 40% opacity pop while keeping responsive opening speed and symmetric fade-to-zero dismissal.
- **Inherited `StatusBar` and `Table` cell typography:** replaced `StatusBar`'s direct-child `.typography(tc.font)` map and `Table`'s inert wrapper `View::typography(tc.cell_font)` with inherited `Style::typography(...)` on the status bar and table cell containers, so nested `Label`, `RichLabel`, and raw text views automatically inherit container typography while preserving explicit per-label overrides and non-Body tiers.
- **Selected-row caption contrast in `ListView`, `TreeView`, and `Table`:** added a thread-local RAII selection-ink scope (`ListTheme::resolved_selection_with_secondary`) entered around selected row/cell callbacks so `Label::caption()`, `Label::secondary()`, and `RichLabel::caption()` (plus `title`/`heading`/`body`) adapt to a WCAG AA (≥ 4.5:1) secondary ink over `selected_bg` instead of keeping low-contrast `colors.text_secondary`, while still honoring explicit caller `.color(...)` overrides.
- **`slider` tiny-step snap overflow:** computed step snapping in `f64` with a finiteness guard in `value_from_pointer` and `value_from_key`, preventing steps below `~1e-31` of the slider range from overflowing to `inf` and clamping drags or key presses to `max`.
- **Unified collection selection fallback styling:** `ListView`, `TreeView`, and `Table` now share `ListTheme::resolved_selection` when `selected_background` or `selected_text` is unset, falling back consistently to `colors.primary` and `best_ink` over the effective selection fill.

## [0.2.0] - 2026-12-19

### Breaking
- **Removed unused `animation` module and re-exports:** deleted `src/animation.rs` and its crate-root / `prelude` re-exports (`Animated`, `AnimationGroup`, `GroupMode`, `Interpolate`, `Tween`). They had no consumers and were never ticked by `AppRunner`; use `lumina`'s declarative view transitions (`Transition`, `animate_style_changes`, `animate_layout`, `animate_children`, `SharedTransition`, `ScrollTimeline`, `transform_driver`) or `lumina::math` primitives (`Spring1D`, `Spring`, `TimedAnimation`, `KeyframeAnimation`, `lumina::Interpolate`) directly.

### Added
- **Searchable Combobox & MultiCombobox widgets (`combobox`, `combobox_items`, `combobox_option`, `combobox_static`, `multi_combobox`, `multi_combobox_items`, `multi_combobox_static`, `ComboboxState`, `MultiComboboxState`, `ComboboxFilter`, `MultiComboboxChipMode`, `MultiComboboxEntry`):**
  - Added popover-backed searchable single-select `Combobox` (under `overlays`) keeping keyboard focus inside `TextInput` while filtering options live (`Fuzzy` with exact/prefix/word-boundary/consecutive ranking and `RichText` match highlighting, `Contains`, `StartsWith`, or external `None` via `on_query_change`), supporting rich `ComboboxOption` items (canonical `.value(...)`, `.description(...)`, `.icon(...)`, hidden `.keywords(...)`, `.disabled(bool)`, `.on_select(...)`), optional freeform entry (`.allow_custom(true)` with a `Use "<query>"` row), inline `×` clear button (`.clearable(true)`), `.open_on_focus(true)`, validation, RTL logical edges, and `Role::ComboBox` + `HasPopup::Listbox` accessibility.
  - Added multi-select token/chip `MultiCombobox` sharing the filtering, highlighting, and anchored popup engine, rendering selected options and custom tags as themed removable chips inside the field with `MultiComboboxChipMode::SingleLineOverflow` (`+N` overflow counter badge, optional `.max_visible_chips(...)`) and `MultiComboboxChipMode::Wrap`, `Backspace` pop on empty query, inline clear-all button, and toggle-keep-open selection (or `.close_on_select(true)`).
  - Added `Popover::blocks_pointer(bool)` / `PopoverRegistration::blocks_pointer` (non-blocking `OverlayFocus::Unreachable` mode preserving underlying input focus) and `Popover::match_anchor_width(bool)` / `PopoverRegistration::match_anchor_width` in `StandardResolver`.
  - Added `StateStore` slots (`combobox`, `combobox_with_value`, `combobox_draft`, `multi_combobox`, `multi_combobox_with_values`, `multi_combobox_draft`) and Pickers gallery specimens in `widgets_demo`.
- **Calendar and DatePicker widgets (`calendar`, `date_picker`, `CivilDate`, `CalendarTheme`):**
  - Added zero-dependency proleptic Gregorian civil calendar types (`CivilDate`, `YearMonth`, `Weekday`, `DateRange`, `ParseDateError`, `CalendarLocale`) with branch-free epoch arithmetic, month-end clamping, ISO 8601 / flexible parsing, and cross-platform `CivilDate::today_utc()` via `web-time`.
  - Added inline `calendar(&CalendarState)` (always available, including non-overlay/embedded builds) supporting single-date and date-range selection with live hover preview, `Days` / `Months` / `Years` drill-down navigation, 2D roving keyboard focus (`Arrow*`, `Home`/`End`, `PageUp`/`PageDown`, `Shift+PageUp`/`Shift+PageDown`, `Enter`/`Space`, `Escape`), `min_date`/`max_date`/`disabled_date` constraints, RTL layout & keyboard reversal, and optional `Today`/`Clear` footer actions.
  - Added popover-backed `date_picker(&DatePickerState)` (under `overlays`) combining direct text entry (default, with `TextInput` IME/clipboard/undo, `Key::Down` + trailing calendar icon popover trigger, and parse/range validation) and read-only button-trigger mode (`.editable(false)`, `Role::ComboBox`, `HasPopup::Grid`), anchored over a focus-trapped themed `Popover` with granular overlay-component rebuilds.
  - Added `CalendarTheme` and `CalendarRangeStyle` (`Connected` gapless horizontal range ribbon default vs. `Separated` individual tiles; defaulted on `Theme`, serialized in `ThemeConfig` under `serde`), `DatePicker::theme` / `DatePicker::on_blur`, and `StateStore` slots (`calendar`, `calendar_draft`, `calendar_range`, `calendar_range_draft`, `date_picker`, `date_picker_draft`).
  - Cached unchanged open `Popover` layers in `StandardResolver` (`ResolvedOverlay::Keep` with reactive `Effect` + anchor-bounds invalidation, mirroring `Presentation` overlays) so open popovers avoid per-frame content rebuilds.
- **Opt-in pure-Rust Markdown widget (`markdown` Cargo feature) and `MarkdownTheme`:**
  - Added `markdown(...)` / `Markdown` backed by `pulldown-cmark` (`default-features = false`, omitted from default and embedded profiles to keep release binaries lean).
  - Supports H1–H6 headings mapped to `TypeRamp` / `TextTier`, `RichText` paragraphs with inline **bold**, *italic*, ~~strikethrough~~, `code`, and clickable `[links](url)` via `on_link` (using grapheme-level `TextHitCache` hit-testing + keyboard navigation), ordered/unordered/nested/GFM task lists (with optional `on_task_toggle`), blockquotes and GFM alert callouts (`> [!NOTE]`/`[!TIP]`/`[!IMPORTANT]`/`[!WARNING]`/`[!CAUTION]`), fenced and indented code blocks with a Copy button (`clipboard` + `on_copy` + timed `"Copied"` feedback), horizontal rules, and GFM tables with column alignments and inline formatting.
  - Added `MarkdownTheme` (defaulted on `Theme`, serialized in `ThemeConfig` under `serde`) and `system_monospace_font_family()`.
- **Browser (wasm32) DevTools & MCP reverse-connect support:** wired `lumina-devtools`'s `WasmDevToolsClient` into `AppRunner` under the `devtools` feature on `wasm32`, added `AppBuilder::devtools_url(...)`, and enabled remote `__devtools_highlight` overlays, F12 element picking, live property editing, synthetic input replay (`drain_input`), motion continuity recording, and async swapchain screenshots for browser-hosted Lumina apps connecting out to Lumina Builder's **Listen for Browser** mode or `lumina-mcp`'s `listen` tool (overridable via `?devtools=<port|url|off>`).
- **Right-to-Left (RTL) layout, overlay, and widget support:**
  - Re-exported `Direction` and `ResolvedDirection` at crate root and in `prelude`, added ambient direction scoping (`current_direction`, `with_direction`, `with_resolved_direction`), preserved direction across `component(...)` partial rebuilds, and added `AppBuilder::direction(...)` plus automatic RTL root propagation in `app_root`.
  - Added `Icon::mirror_in_rtl(bool)` (mirroring directional glyphs and horizontally flipping SVG/texture icons in RTL).
  - Wired resolved tree direction into `StandardResolver` overlays (`Drawer`, `Modal`, `Sheet`, `Popover`, `Dropdown`, `Tooltip`, `ContextMenu`, `ToastHost`), `DrawerEdge::resolve_for`, `Alignment::resolve_for`, and `NavigationStack` screen transitions (including RTL interactive back-swipe direction).
  - Wired RTL scrolling and scrollbars across `scroll_registry`, `scroll_view`, `scrollbar`, and `reveal_in_tree` (positive horizontal content translation, inline-end vertical scrollbar & gutter, inline-start horizontal thumb & inverted drag/track-click math, and flipped Left/Right keyboard stepping).
  - Wired visual Left/Right cursor and selection stepping via `TextHitCache` into `text_input` and `text_area`, and updated directional widgets (`slider`, `progress_bar`, `toggle`, `split_view`, `tree_view`, `disclosure_group`, `breadcrumb`, `menu`/`menu_bar`, `tabs`, `segmented_control`, `table`, `toast`, `select`, `text_area`) and inline logical edges across the widget library.

### Changed
- Updated `lumina-engine` and `lumina-devtools` dependencies to `0.2` (lockstep core stack `0.2` release).

### Fixed
- **`text_input` trailing icon fires on `on_click` instead of `on_pointer_down`:** `TextInput::on_trailing_icon` now consumes `PointerDown` (preventing text-field caret/drag theft) and invokes its callback on `on_click` (release) with a stable key, fixing press-drag-cancel and preventing popovers opened from a trailing icon (such as `date_picker`) from immediately dismissing on the matching `PointerUp`.
- **`button` fallback contrast ink and `status_bar` caller color overrides:** replaced `button`'s legacy `luminance > 0.5` fallback with `theme::best_ink` for unset `primary_text` and `danger_text` fills (fixing low-contrast white text over mid-luminance accents/danger colors like `#FF8080`), and moved `status_bar`'s default text color onto each section container's `Style::text_color` so caller `.color(...)` overrides and nested label trees resolve without being clobbered.
- **Live announcements for validation, `error_state`, and `toast`:** wired `Role::Alert` + `Live::Assertive` (errors) and `Role::Status` + `Live::Polite` (warnings) onto `validation_message_drawer` plus `a11y_description` on invalid `text_input`, `text_area`, `select`, and `number_input` controls; added `Live::Assertive` and full headline+description labels to `error_state`; aligned polite `Toast` variants (`Info`/`Success`/`Warning`) to `Role::Status` alongside `Role::Alert` + `Live::Assertive` for `ToastVariant::Error`.

## [0.1.2] - 2026-12-18

### Breaking
- **`table` and `tree_view` `'static` bounds:** Rebasing `table` and virtualized `tree_view` onto `virtual_list` requires `T: Clone + 'static` and `'static` cell/row render closures (matching `virtual_list` and `list_view`). Callers that previously borrowed local state in row/cell closures should clone or move owned values into the closure.

### Changed
- **Updated `lumina-engine` dependency floor to `0.1.3`:** picks up chained view key/focus/blur handlers (`0.1.2`) and compositor fixes for transformed-tree overlays, clipped overlay text phases, `ContentLayerCache` texture generation invalidation, and zero-opacity backdrop short-circuiting (`0.1.3`).
- **Rebased `table` and virtualized `tree_view` onto `virtual_list`:** both widgets now share block-quantized component windowing, unified runner-driven scroll physics, render-time scrollbar fades, and full `RowExtent` support — including auto-measured variable-height `RowExtent::Estimated` rows, `VirtualListState` bindings (`.state(&VirtualListState)`), `.row_extent(...)`, `.overscan(...)`, `.overscroll(...)`, and `.key(...)`. Both now carry `focus_on_itself` keyboard focus indicators and full keyboard navigation (including `on_activate` via Enter/double-click and Shift/Cmd/Ctrl click selection on `table`, plus arrow expand/collapse/parent navigation on virtualized `tree_view`).

### Fixed
- **Wired `FocusRingTheme::keyboard_only`:** themes with `keyboard_only: false` (High Contrast, Breeze) now keep focus indicators visible after pointer clicks across `AppRunner`, `HeadlessSession`, `run_post_build`, and the visual test harness (exposed via `sync_focus_visibility`).
- **Fixed missing `FocusIndicatorStyle::Underline` under keyboard focus:** lifted underline indicators to `z_index(1.0)` so cached scroll containers (`list_view`, `table`, `tree_view`) no longer paint over them, gated gel-button focus halos on `FocusIndicatorStyle::Ring` so `Underline` is honored on all themes, and wired `focus_on_itself` onto `table`, `tree_view`, `color_picker` (`Role::Slider` SV/hue/alpha controls), `menu_bar` titles, and interactive `chip` controls.
- **Fixed High Contrast switch/slider track contrast:** added dedicated `TRACK_BG` (`#8C8C8C`, 3.36:1 on white / 3.34:1 vs accent / 6.25:1 vs knob) and `DARK_TRACK_BG` (`#616161`, 3.39:1 on black / 3.22:1 vs accent / 6.19:1 vs knob) palette tokens replacing the 1.5:1 `DISABLED_BG` on enabled slider, switch, progress, and scrollbar tracks to clear WCAG 2.1 SC 1.4.11 (>= 3:1).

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
