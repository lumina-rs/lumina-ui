//! # Lumina UI
//!
//! Production-ready UI widgets built on the [Lumina](https://github.com/lumina-rs/lumina) compositor.
//!
//! While Lumina provides the rendering foundation (SDF shapes, text, layout, effects),
//! this crate provides widget functions and layout helpers for building UIs.
//!
//! ## Quick Start
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//!
//! // Build UI with widget functions
//! let ui = vstack([
//!     label("Welcome!").title().build(),
//!
//!     button("Click me")
//!         .variant(ButtonVariant::Primary)
//!         .build()
//!         .on_click(|| {}),
//! ])
//! .gap(Space::Lg)
//! .padding(Space::Xxl)
//! .build();
//!
//! // Create ViewTree and compute layout
//! let mut tree = ViewTree::new(ui)?;
//! tree.compute_layout_with_text(width, height, &mut measurer)?;
//!
//! // Render
//! let quads = tree.generate_quads();
//! renderer.frame(clear_color, time)?.quads(&quads).present()?;
//! ```
//!
//! ## Architecture
//!
//! Lumina UI uses **widget functions** that return `lumina::View`:
//!
//! - `button(label)` → `View` with hover/press states, focus ring
//! - `checkbox(&signal, label)` → `View` bound to reactive state
//! - `vstack([...])` → `View` with vertical flexbox layout
//!
//! State is managed via `lumina::Signal<T>` for reactive updates.
//! Events are handled via View's `.on_click()`, `.on_key_down()`, etc.
//!
//! ## Advanced Effects
//!
//! For rich visual effects beyond standard widget styling, use Lumina's
//! Material system directly via `Style::with_material()`:
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//!
//! // Shimmer button
//! button("Submit").build()
//!     .style(Style::new().with_material(
//!         Material::new().surface_effect(SurfaceEffect::Shimmer, 0.08)
//!     ));
//!
//! // Cursor-tracking glass panel
//! panel().glass(12.0).build()
//!     .style(Style::new().with_material(
//!         Material::glass(GlassVariant::Regular, ColorScheme::Light)
//!             .dynamic_lighting(LightingMode::Cursor, 0.4)
//!     ));
//! ```
//!
//! See the `effects_showcase` example and [`Material`](lumina::Material) docs for the full
//! effects catalog.

// Construction-time developer diagnostics (warn_once! macro)
mod diagnostics;
// Per-window ambient state isolation (multi-window runner + single-window default)
pub(crate) mod window_scope;

// Anchored alignment vocabulary (shared by ContextMenuTheme and overlays)
mod alignment;
pub use alignment::Alignment;

// Re-export lumina's capture-cloning helper macro and Store types at crate root
// so `lumina-ui`-only apps can write `#[derive(Store)] #[store(crate = lumina_ui)]`.
pub use lumina::{
    AndroidSharePayload, Direction, DragOperation, FlexWrap, FontFeature, FontFeatures,
    FontVariation, FontVariations, HapticKind, MacosTitlebarStyle, MacosUtilityWindow,
    MacosVibrancy, MacosVibrancyMaterial, MacosVibrancyState, MacosWindowChrome, MacosWindowLevel,
    MobileDocumentPickerConfig, MobilePhotoResult, MobilePickerResult, Notification,
    NotificationError, OptionField, OutboundDragItem, OutboundDragPayload, PathSegment,
    ResolvedDirection, RichClipboardPayload, ShareItem, SpellChecker, SpellRange, Store,
    StoreField, StorePath, UnderlineStyle, VariationTag, clone, send_notification, trigger_haptic,
};

// Native desktop file dialogs (opt-in `file-dialogs` feature)
#[cfg(all(
    feature = "file-dialogs",
    not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
))]
pub use lumina::{FileDialog, FileDialogConfig, FileFilter};

// Pure-Rust vector PDF export (opt-in `pdf` feature)
#[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
pub use lumina::write_view_tree_to_pdf;
#[cfg(feature = "pdf")]
pub use lumina::{
    DEFAULT_PDF_SCALE, PdfDocument, PdfExportError, PdfExportOptions, PdfFitMode, PdfMargins,
    PdfMetadata, PdfPageSize, export_view, export_view_tree,
};

/// Wraps `view` in the active [`ThemeContext`] root styling (theme background,
/// default text color, font family, and typography) and exports it to a
/// single-page vector PDF 1.7 byte buffer.
///
/// Runs purely on the CPU with zero GPU or window dependencies — works on
/// desktop, mobile, headless CI, and `wasm32-unknown-unknown`.
#[cfg(feature = "pdf")]
pub fn export_themed_view_to_pdf(
    view: lumina::View,
    width: f32,
    height: f32,
    options: &PdfExportOptions,
) -> Result<Vec<u8>, PdfExportError> {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let mut root_style = lumina::Style::new()
        .width(width)
        .height(height)
        .background(colors.background)
        .text_color(colors.text)
        .font_family(theme.font_family());
    if let Some(features) = theme.font_features() {
        root_style = root_style.font_features(features);
    }
    let root = lumina::View::new().style(root_style).child(view);
    let mut opts = options.clone();
    if opts.background.is_none() {
        opts.background = Some(colors.background);
    }
    lumina::export_view(root, width, height, &opts)
}

// Theming system
pub mod theme;
pub use theme::{
    AdwaitaTheme, AquaTheme, BreezeTheme, ButtonOrder, ButtonSurface, CalendarRangeStyle,
    CalendarTheme, CodeEditorTheme, ContextMenuTheme, ContrastGrade, ControlPlacement,
    ControlShape, Density, DialogTheme, DragTheme, ElevationStyle, EmberTheme, FocusIndicatorStyle,
    FrostedTheme, GlassTheme, Gloss, HandleStyle, HandleTheme, HighContrastTheme, HighlightAnchor,
    InteractionFeedback, MagnifierStyle, MagnifierTheme, MarkdownTheme, MotionProfile,
    ObsidianTheme, Oklch, PopoverTheme, Radius, ScrollOverscroll, SegmentedControlStyle,
    SegmentedControlTheme, SeparatorStyle, ShadowLevel, ShadowPreset, SolsticeTheme, Space,
    SpinnerStyle, StyledText, SurfaceHighlight, SurfaceLabel, SurfaceRamp, SyntaxPalette,
    TextColorRole, TextDensity, TextFieldVariant, TextMetrics, TextTier, TextTierStyle,
    TextWeightRole, ThemeColorRole, ThemeContext, ThemePolarity, TintedSurface, TypeRamp,
    TypeScale, VistaTheme, Win11Theme, accessible_ink, adwaita_palette, aqua_palette, best_ink,
    breeze_palette, composite_over, contrast_ratio, derive_focus_ring, derive_hover,
    derive_pressed, derive_semantic_harmonics, derive_surface_ramp, ember_palette, frosted_palette,
    glass_dark_palette, glass_palette, high_contrast_palette, nudge_for_contrast,
    nudge_lightness_for_contrast, obsidian_palette, retint_hue, solstice_palette,
    system_font_family, system_monospace_font_family, tinted_surface, tonal_surface, vista_palette,
    win11_palette, with_dark_theme, with_light_theme, with_theme,
};
#[cfg(feature = "serde")]
pub use theme::{
    BUILTIN_THEME_NAMES, CustomTheme, ShadowScale, ThemeConfig, ThemeError, ThemeSeed,
    resolve_builtin_theme,
};

// Component primitive (isolated rebuild scope)
pub mod component;
pub use component::{component, component_state, process_partial_updates, sync_components};

// Keyed persistent widget-state store
pub mod state_store;
pub use state_store::StateStore;

// Navigation runtime (route stack + per-entry state)
pub mod back;
pub use back::{BackHandlerRegistration, dispatch_back, has_back_targets};

pub mod nav;
pub use nav::{
    EntryScope, NavEntry, NavPath, NavTransition, NavTransitionSpec, NavigationStack, PopAttempt,
    PopSource,
};

// Shared-element (hero) transitions for state-driven view swaps
pub mod shared_transition;
pub use shared_transition::{SharedTransition, shared_transition, transition_group};

// App runner
#[cfg(feature = "app-runner")]
mod app;
#[cfg(all(feature = "app-runner", feature = "overlays"))]
pub use app::MenuBarStyle;
#[cfg(feature = "app-runner")]
pub use app::{
    ACTION_TRACE_SCOPE, ActionBinding, ActionId, ActionRegistry, ActionSpec, AppBuilder,
    AppContext, AppRunError, ClosePolicy, ForeignTextureUpdater, SetupContext, UnloadDecision,
    WindowId, WindowManager, WindowSpec, app,
};
#[cfg(any(feature = "app-runner", feature = "test-harness"))]
mod app_root;
#[cfg(all(feature = "app-runner", target_os = "android"))]
pub use app::AndroidApp;
#[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
pub use app::{
    FileDropEvent, MainThreadSender, SignalSender, drag_window, request_close,
    set_window_decorations,
};
#[cfg(all(
    feature = "app-runner",
    feature = "headless",
    not(target_arch = "wasm32")
))]
pub use app::{ScriptAction, SnapConfig, SnapError};
#[cfg(any(feature = "app-runner", feature = "test-harness"))]
pub use app_root::app_root;

// Layout helpers
pub mod layout;
pub use layout::{
    Divider, FormLayout, HStack, Label as LabelView, ListDetail, PageContainer, ResponsiveGrid,
    Spacer, VStack, Viewport, ZStack, columns, divider, field, form, hstack, label, list_detail,
    page, responsive_grid, section, spacer, vstack, zstack,
};
#[cfg(feature = "overlays")]
pub use layout::{SidebarLayout, sidebar_layout};

// Responsive size classes over the ambient viewport
pub mod responsive;
pub use responsive::{Adaptive, Breakpoints, SizeClass, adaptive, set_breakpoints, width_class};

// Built-in SVG icons for widget chrome
pub mod icons;
pub use icons::WidgetIcons;

// Widget implementations
pub mod widgets;
#[cfg(feature = "svg")]
pub use widgets::EmbeddedIconSet;
pub use widgets::validation::{
    self, Email, FieldRule, MaxLength, MinLength, Pattern, Range, RegexPattern, Required, Url,
    ValidationResult, ValidationRule, ValidationState, ValidationTrigger, evaluate_rules,
    is_valid_regex,
};
pub use widgets::{Alert, AlertVariant, alert};
pub use widgets::{Badge, BadgeVariant, Chip, badge, chip};
pub use widgets::{Breadcrumb, breadcrumb};
pub use widgets::{
    Button, ButtonVariant, ControlSize, ControlSizeMetrics, button, current_control_size,
    with_control_size,
};
pub use widgets::{
    Calendar, CalendarLocale, CalendarState, CalendarView, CivilDate, DateRange, ParseDateError,
    Weekday, YearMonth, calendar,
};
pub use widgets::{Canvas, canvas};
pub use widgets::{Checkbox, checkbox};
pub use widgets::{
    CodeEditor, CodeEditorState, DiagnosticSeverity, EditorDiagnostic, FnHighlighter, GutterMarker,
    GutterMarkerKind, ResolvedSyntaxPalette, ScrollAlign, SyntaxHighlighter, code_editor,
    fn_highlighter,
};
pub use widgets::{Collapsible, collapsible};
pub use widgets::{ColorPicker, Hsl, Hsv, color_picker};
#[cfg(feature = "overlays")]
pub use widgets::{
    Combobox, ComboboxFilter, ComboboxOption, ComboboxState, MultiCombobox, MultiComboboxChipMode,
    MultiComboboxEntry, MultiComboboxState, combobox, combobox_items, combobox_option,
    combobox_static, multi_combobox, multi_combobox_items, multi_combobox_static,
};
#[cfg(feature = "overlays")]
pub use widgets::{
    CommandItem, CommandPalette, CommandPaletteState, FuzzyMatch, command_palette, fuzzy_match,
};
#[cfg(feature = "overlays")]
pub use widgets::{
    ContextMenu, MenuBar, MenuBarDirection, edit_menu, edit_menu_entries, menu_bar, menu_bar_item,
};
pub use widgets::{
    DECELERATION_FAST, DECELERATION_NORMAL, DEFAULT_SCROLL_SENSITIVITY, INPUT_GRACE_PERIOD,
    ListItem, ListState, ListView, MAX_MOMENTUM_VELOCITY, RUBBER_BAND_COEFFICIENT, ScrollAxis,
    ScrollController, ScrollState, ScrollbarConfig, ScrollbarGutter, ScrollbarState, Scroller,
    SelectionState, VELOCITY_THRESHOLD, VELOCITY_WINDOW, list_view, scrollbar_view,
};
#[cfg(feature = "overlays")]
pub use widgets::{DatePicker, DatePickerState, date_picker};
pub use widgets::{Dialog, DialogShell, alert_dialog, confirm_dialog, dialog_shell, input_dialog};
pub use widgets::{DragPreview, Draggable, DropZone, drag_preview, draggable, drop_zone};
pub use widgets::{EmptyState, empty_state};
pub use widgets::{ErrorState, error_state};
pub use widgets::{
    ForeignViewport, ViewportEvent, ViewportMagnifyEvent, ViewportResizeEvent, ViewportScrollEvent,
    foreign_viewport, sync_viewports,
};
pub use widgets::{Icon, IconButton, IconSet, IconSource, icon, icon_button};
pub use widgets::{Image, image};
pub use widgets::{InteractiveSurface, interactive_surface};
#[cfg(feature = "toast")]
pub use widgets::{MAX_VISIBLE_TOASTS, ToastHost, ToastId, ToastPosition};
#[cfg(feature = "markdown")]
pub use widgets::{Markdown, markdown};
#[cfg(feature = "overlays")]
pub use widgets::{
    Menu, MenuBarItem, MenuEntry, MenuItem, menu, menu_item, menu_section, menu_separator,
};
#[cfg(feature = "overlays")]
pub use widgets::{MenuButton, menu_button};
pub use widgets::{NumberInput, NumberInputState, ScrollToStep, number_input};
pub use widgets::{Panel, PanelVariant, panel};
pub use widgets::{ProgressBar, Spinner, progress_bar, spinner};
pub use widgets::{RadioButton, RadioGroup, radio_button, radio_group};
pub use widgets::{RichLabel, rich_label};
pub use widgets::{RowExtent, RowLayout, VirtualList, VirtualListState, virtual_list};
pub use widgets::{ScrollViewBuilder, scroll_view, scroll_view_static};
pub use widgets::{
    SegmentedControl, segmented_control, segmented_control_controlled, segmented_control_static,
};
#[cfg(feature = "overlays")]
pub use widgets::{
    Select, SelectOption, SelectState, select, select_items, select_items_with_state,
    select_option, select_with_state,
};
pub use widgets::{SelectableText, SelectableTextState};
pub use widgets::{ShortcutLabel, ShortcutOverlay, shortcut_label, shortcut_overlay};
pub use widgets::{
    Skeleton, SkeletonLine, skeleton, skeleton_block, skeleton_circle, skeleton_line,
};
pub use widgets::{Slider, slider};
pub use widgets::{SortDirection, Table, TableColumn, table};
pub use widgets::{SplitDirection, SplitView, split_view};
pub use widgets::{StatusBar, status_bar};
pub use widgets::{Tabs, tabs};
pub use widgets::{TextArea, text_area};
pub use widgets::{TextFieldState, TextInput, text_input};
pub use widgets::{Toast, ToastVariant, toast};
pub use widgets::{Toggle, toggle, toggle_knob_key};
#[cfg(feature = "overlays")]
pub use widgets::{Toolbar, ToolbarItem, toolbar};
#[cfg(feature = "overlays")]
pub use widgets::{ToolbarOverflow, ToolbarPriority};
pub use widgets::{TreeNode, TreeView, tree_view};

// Overlay system (tooltips, dropdowns, modals)
#[cfg(feature = "overlays")]
pub mod overlay;
#[cfg(feature = "overlays")]
pub use overlay::{
    Backdrop, ContextMenuRegistration, Detent, DrawerEdge, Dropdown, DropdownRegistration,
    Floating, FloatingRegistration, Modal, ModalBackdrop, OverlayLayer, OverlayRegistration,
    OverlayResolver, Popover, PopoverRegistration, PopoverSurface, PresentExt, Presentation,
    PresentationRegistration, Presented, StandardResolver, Tooltip, TooltipContent,
    TooltipRegistration, UserDismissReason, popover_panel,
};
#[cfg(all(feature = "overlays", feature = "toast"))]
pub use overlay::{ToastLayerExt, ToastStackRegistration};

// Developer tools (visual inspector panel, performance profiler, trace scope)
#[cfg(any(feature = "inspector", feature = "profiler", feature = "trace-viewer"))]
pub mod tools;
#[cfg(feature = "trace-capture")]
pub use lumina_devtools::trace::{
    CustomCounterSample, FrameSpikeInfo, FrameSpikeTrigger, SpanDiffEntry, SpanHotspot,
    TraceAnalyzerConfig, TraceBudget, TraceCapture, TraceDiff, TraceError, TraceRecorderHandle,
    TraceRingConfig, TraceRingLayer, TraceSession,
};
#[cfg(any(feature = "inspector", feature = "profiler"))]
pub use tools::DockSide;
#[cfg(feature = "profiler")]
pub use tools::ProfilerPanel;
#[cfg(feature = "inspector")]
pub use tools::{ElementInfo, InspectorPanel, PropertyEdit};
#[cfg(feature = "trace-viewer")]
pub use tools::{
    FlamegraphViewMode, TraceScopeCallbacks, TraceScopeConfig, TraceScopePanel, WireframeLayer,
};
#[doc(hidden)]
#[cfg(all(feature = "profiler", feature = "testing"))]
pub use tools::{FrameDetail, ProfileSnapshot, TimelineBar};

// Extractable example scenes for headless smoke testing
#[doc(hidden)]
#[cfg(feature = "example-scenes")]
pub mod example_scenes;

// Public CPU-first (and optional GPU) test harness for downstream apps
#[cfg(feature = "test-harness")]
pub mod testing;

// Internationalization: pure-Rust ICU4X formatting, non-Gregorian calendars,
// CLDR script directionality, and pluggable string-catalog / Fluent hooks.
#[cfg(feature = "i18n")]
pub mod i18n;

// ============================================================================
// Ambient Layout Direction
// ============================================================================

thread_local! {
    static AMBIENT_DIRECTION: RefCell<Vec<ResolvedDirection>> = const { RefCell::new(Vec::new()) };
}

/// RAII guard restoring the previous ambient direction on drop.
pub(crate) struct DirectionGuard;

impl Drop for DirectionGuard {
    fn drop(&mut self) {
        let _ = AMBIENT_DIRECTION.try_with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

pub(crate) fn enter_direction_scope(direction: ResolvedDirection) -> DirectionGuard {
    AMBIENT_DIRECTION.with(|stack| {
        stack.borrow_mut().push(direction);
    });
    DirectionGuard
}

/// Returns the ambient resolved layout direction (`Ltr` by default).
///
/// Widgets consult this during `.build()` for directional iconography,
/// keyboard stepping, and pointer mapping. Set via [`with_direction`].
pub fn current_direction() -> ResolvedDirection {
    AMBIENT_DIRECTION.with(|stack| {
        stack
            .borrow()
            .last()
            .copied()
            .unwrap_or(ResolvedDirection::Ltr)
    })
}

/// Runs `f` with an ambient layout direction scope (`Ltr`, `Rtl`, or `Auto`
/// inheriting the enclosing direction) and applies `.direction(direction)` to
/// the returned [`View`](lumina::View).
///
/// Matches [`with_theme`] and
/// [`with_control_size`]: both `ViewTree`
/// layout inheritance and `lumina-ui` directional widgets (`Icon::mirror_in_rtl`,
/// `Slider`, `TreeView`, `Tabs`, `ScrollView`, `Menu`, etc.) observe the scope,
/// including across lazy [`component()`] rebuilds.
pub fn with_direction(direction: Direction, f: impl FnOnce() -> lumina::View) -> lumina::View {
    let inherited = current_direction();
    let resolved = direction.resolve(inherited, None);
    let view = {
        let _guard = enter_direction_scope(resolved);
        f()
    };
    view.direction(direction)
}

/// Runs `f` inside a [`ResolvedDirection`] ambient scope without wrapping or
/// mutating a [`View`](lumina::View) (useful for overlay builders and non-View helpers).
pub fn with_resolved_direction<R>(direction: ResolvedDirection, f: impl FnOnce() -> R) -> R {
    let _guard = enter_direction_scope(direction);
    f()
}

// ============================================================================
// Ambient Timer
// ============================================================================

use lumina::TimerHandle;
use std::cell::RefCell;

/// Sets the ambient [`TimerHandle`] for widgets that need deferred callbacks.
///
/// Call this once during application setup, passing a handle obtained from
/// [`InteractionContext::timer_handle()`](lumina::InteractionContext::timer_handle).
/// Widgets like [`Menu`] and [`MenuBar`] will automatically use it for
/// hover-to-open/close delays on submenus.
///
/// # Example
///
/// ```ignore
/// let mut ctx = InteractionContext::new();
/// lumina_ui::set_timer(ctx.timer_handle());
/// ```
pub fn set_timer(handle: TimerHandle) {
    window_scope::with_ambient(|ambient| {
        *ambient.timer.borrow_mut() = Some(handle);
    });
}

/// Returns the ambient [`TimerHandle`], if one has been set via [`set_timer()`].
pub fn current_timer() -> Option<TimerHandle> {
    window_scope::with_ambient(|ambient| ambient.timer.borrow().clone())
}

// ---------------------------------------------------------------------------
// Ambient Display Preferences
// ---------------------------------------------------------------------------

mod preferences;
pub use preferences::{
    follow_headless, follow_preferences, follow_renderer, preference_overrides, preferences,
    set_preference_overrides, system_preferences, toggle_color_scheme,
};

// ---------------------------------------------------------------------------
// Ambient Text Hit-Test Cache
// ---------------------------------------------------------------------------

use lumina::TextHitCache;
use std::collections::HashMap;

/// Sets the ambient text hit-test cache (called by the app after each render frame).
///
/// The cache maps view keys to grapheme boundary positions, enabling
/// click-to-position in text input widgets. A key whose rows changed wakes
/// whatever read it through [`with_text_geometry`]; the origin alone moving
/// does not, since an ancestor scrolling moves it and changes nothing a build
/// reads from it.
pub fn set_text_hit_cache(cache: HashMap<String, TextHitCache>) {
    let (woken, woken_origin): (Vec<Signal<u64>>, Vec<Signal<u64>>) =
        window_scope::with_ambient(|ambient| {
            let previous = std::mem::replace(&mut *ambient.text_hit_cache.borrow_mut(), cache);
            let current = ambient.text_hit_cache.borrow();
            let rows_changed = |key: &str| match (previous.get(key), current.get(key)) {
                (Some(was), Some(now)) => {
                    was.rows != now.rows || was.line_height != now.line_height || was.rtl != now.rtl
                }
                (None, None) => false,
                _ => true,
            };
            let origin_or_rows_changed = |key: &str| match (previous.get(key), current.get(key)) {
                (Some(was), Some(now)) => {
                    was.text_origin != now.text_origin
                        || was.rows != now.rows
                        || was.line_height != now.line_height
                        || was.rtl != now.rtl
                }
                (None, None) => false,
                _ => true,
            };
            let woken = {
                let mut revisions = ambient.text_geometry_revisions.borrow_mut();
                let woken = revisions
                    .iter()
                    .filter(|(key, _)| rows_changed(key))
                    .map(|(_, revision)| revision.clone())
                    .collect();
                revisions.retain(|key, _| current.contains_key(key));
                woken
            };
            let woken_origin = {
                let mut revisions = ambient.text_origin_revisions.borrow_mut();
                let woken = revisions
                    .iter()
                    .filter(|(key, _)| origin_or_rows_changed(key))
                    .map(|(_, revision)| revision.clone())
                    .collect();
                revisions.retain(|key, _| current.contains_key(key));
                woken
            };
            (woken, woken_origin)
        });
    for revision in woken.into_iter().chain(woken_origin) {
        revision.update(|r| *r = r.wrapping_add(1));
    }
}

/// Synchronizes the ambient text hit-test cache in place from `source`
/// without allocating in steady state or during pure scroll-origin shifts.
#[cfg_attr(not(feature = "app-runner"), allow(dead_code))]
pub(crate) fn sync_text_hit_cache_from(source: &HashMap<String, TextHitCache>) {
    let (woken, woken_origin): (Vec<Signal<u64>>, Vec<Signal<u64>>) =
        window_scope::with_ambient(|ambient| {
            if source.is_empty()
                && ambient.text_hit_cache.borrow().is_empty()
                && ambient.text_geometry_revisions.borrow().is_empty()
                && ambient.text_origin_revisions.borrow().is_empty()
            {
                return (Vec::new(), Vec::new());
            }

            let mut current = ambient.text_hit_cache.borrow_mut();
            let rows_changed = |key: &str| match (current.get(key), source.get(key)) {
                (Some(was), Some(now)) => {
                    was.rows != now.rows || was.line_height != now.line_height || was.rtl != now.rtl
                }
                (None, None) => false,
                _ => true,
            };
            let origin_or_rows_changed = |key: &str| match (current.get(key), source.get(key)) {
                (Some(was), Some(now)) => {
                    was.text_origin != now.text_origin
                        || was.rows != now.rows
                        || was.row_bounds != now.row_bounds
                        || was.line_height != now.line_height
                        || was.rtl != now.rtl
                }
                (None, None) => false,
                _ => true,
            };
            let woken = {
                let mut revisions = ambient.text_geometry_revisions.borrow_mut();
                let woken = revisions
                    .iter()
                    .filter(|(key, _)| rows_changed(key))
                    .map(|(_, revision)| revision.clone())
                    .collect();
                revisions.retain(|key, _| source.contains_key(key));
                woken
            };
            let woken_origin = {
                let mut revisions = ambient.text_origin_revisions.borrow_mut();
                let woken = revisions
                    .iter()
                    .filter(|(key, _)| origin_or_rows_changed(key))
                    .map(|(_, revision)| revision.clone())
                    .collect();
                revisions.retain(|key, _| source.contains_key(key));
                woken
            };

            current.retain(|k, _| source.contains_key(k));
            for (k, now) in source {
                if let Some(was) = current.get_mut(k) {
                    if was.rows == now.rows
                        && was.row_bounds == now.row_bounds
                        && was.line_height == now.line_height
                    {
                        was.text_origin = now.text_origin;
                    } else {
                        *was = now.clone();
                    }
                } else {
                    current.insert(k.clone(), now.clone());
                }
            }

            (woken, woken_origin)
        });

    for revision in woken.into_iter().chain(woken_origin) {
        revision.update(|r| *r = r.wrapping_add(1));
    }
}

/// Maps window coordinates to a byte offset in the text identified by `key`.
///
/// Returns `None` if no cache exists for the key or the coordinates
/// don't resolve to a valid position.
pub fn text_hit_test(key: &str, window_x: f32, window_y: f32) -> Option<usize> {
    window_scope::with_ambient(|ambient| {
        ambient
            .text_hit_cache
            .borrow()
            .get(key)
            .and_then(|cache| cache.hit_test(window_x, window_y))
    })
}

/// Maps a byte offset in the text identified by `key` to its logical
/// window-space caret rectangle `(x, y, 1.0, line_height)`.
///
/// Inverse of [`text_hit_test`]: uses the shaped grapheme boundaries and row
/// bounds recorded on the last presented frame (including scroll-cache
/// translations). Read inside a build or overlay closure, subscribes to
/// origin and row updates for `key`.
pub fn text_caret_rect(key: &str, byte_offset: usize) -> Option<lumina::Rect> {
    let revision = window_scope::with_ambient(|ambient| {
        ambient
            .text_origin_revisions
            .borrow_mut()
            .entry(key.to_string())
            .or_insert_with(|| Signal::new(0))
            .clone()
    });
    revision.get();
    window_scope::with_ambient(|ambient| {
        let cache = ambient.text_hit_cache.borrow();
        let hit = cache.get(key)?;
        let (row, x) = hit.caret_position(byte_offset).unwrap_or((0, 0.0));
        let (y_top, height) = hit
            .row_bounds
            .get(row)
            .map(|&(top, height)| (top, height.max(1.0)))
            .unwrap_or_else(|| (row as f32 * hit.line_height, hit.line_height.max(1.0)));
        Some(lumina::Rect::new(
            hit.text_origin[0] + x,
            hit.text_origin[1] + y_top,
            1.0,
            height,
        ))
    })
}

/// Maps a selection `(anchor, active)` in the text identified by `key` to its
/// logical-order `(start_rect, end_rect)` window-space edge rectangles.
pub fn text_selection_rects(
    key: &str,
    anchor: usize,
    active: usize,
) -> Option<(lumina::Rect, lumina::Rect)> {
    let lo = anchor.min(active);
    let hi = anchor.max(active);
    Some((text_caret_rect(key, lo)?, text_caret_rect(key, hi)?))
}

/// Runs `f` on the rows the text keyed `key` was laid out in on the last
/// presented frame, or returns `None` if that frame drew no edit state for
/// it.
///
/// Only text carrying a [`TextEditInfo`](lumina::TextEditInfo) is recorded.
/// Read inside a build, the build re-runs when those rows change, so a
/// widget that sized or scrolled itself from a stale layout corrects itself
/// on the next frame.
pub fn with_text_geometry<R>(key: &str, f: impl FnOnce(&TextHitCache) -> R) -> Option<R> {
    let revision = window_scope::with_ambient(|ambient| {
        ambient
            .text_geometry_revisions
            .borrow_mut()
            .entry(key.to_string())
            .or_insert_with(|| Signal::new(0))
            .clone()
    });
    revision.get();
    window_scope::with_ambient(|ambient| ambient.text_hit_cache.borrow().get(key).map(f))
}

/// Non-reactive snapshot read of the text geometry cached for `key` on the
/// last presented frame. Safe to call inside pointer/click handlers without
/// subscribing to or allocating a reactive revision signal.
pub(crate) fn read_text_geometry<R>(key: &str, f: impl FnOnce(&TextHitCache) -> R) -> Option<R> {
    window_scope::with_ambient(|ambient| ambient.text_hit_cache.borrow().get(key).map(f))
}

// ---------------------------------------------------------------------------
// Safe-area insets (per-window reactive ambient signal)
// ---------------------------------------------------------------------------

fn safe_area_insets_signal() -> Signal<lumina::api::SafeAreaInsets> {
    window_scope::with_ambient(|ambient| ambient.safe_area_insets.clone())
}

/// Sets the ambient safe-area insets (called by the app runner each frame).
///
/// No-ops when `insets` equals the current value so steady frames never trigger
/// spurious rebuilds; when insets change (keyboard appear/dismiss, rotation,
/// split-screen), any build closure that read [`safe_area_insets`] re-runs.
pub fn set_safe_area_insets(insets: lumina::api::SafeAreaInsets) {
    let sig = safe_area_insets_signal();
    if sig.get_untracked() != insets {
        sig.set(insets);
    }
}

/// Window regions obscured by platform UI, in logical pixels.
///
/// The dominant producer is the on-screen keyboard and system bars on mobile
/// web, Android, and iOS; desktop reads all-zero. Reading this inside a build
/// closure creates a reactive dependency so layouts rebuild immediately when
/// the keyboard appears or disappears, or the device rotates.
pub fn safe_area_insets() -> lumina::api::SafeAreaInsets {
    safe_area_insets_signal().get()
}

// ---------------------------------------------------------------------------
// Titlebar clearance (per-window reactive ambient signal)
// ---------------------------------------------------------------------------

fn titlebar_clearance_signal() -> Signal<f32> {
    window_scope::with_ambient(|ambient| ambient.titlebar_clearance.clone())
}

/// Sets the ambient leading titlebar clearance for the active window, in
/// logical pixels (called by the app runner).
///
/// Non-finite or negative values clamp to `0.0`. No-ops when the sanitized
/// value equals the current value so steady frames never trigger spurious
/// rebuilds.
pub fn set_titlebar_clearance(clearance: f32) {
    let clearance = if clearance.is_finite() {
        clearance.max(0.0)
    } else {
        0.0
    };
    let sig = titlebar_clearance_signal();
    if sig.get_untracked() != clearance {
        sig.set(clearance);
    }
}

/// Leading horizontal clearance, in logical pixels, reserved for native
/// in-frame window controls (such as macOS traffic-light buttons inside a
/// unified titlebar).
///
/// Returns `0.0` on non-macOS targets (Linux, Windows, web, mobile), on
/// standard decorated windows without full-size content, on undecorated
/// windows, and in native macOS full-screen mode. Reading this inside a build
/// closure creates a reactive dependency so toolbars automatically adjust when
/// window chrome or full-screen state changes — without `#[cfg(target_os = "macos")]`
/// layout guards.
pub fn titlebar_clearance() -> f32 {
    titlebar_clearance_signal().get()
}

// ---------------------------------------------------------------------------
// Ambient Viewport Signal
// ---------------------------------------------------------------------------

/// Returns the ambient viewport signal for the active window.
///
/// Reading it inside a build closure creates a reactive dependency: the
/// build re-runs when that window resizes. Outside an app runner (visual
/// tests, headless rendering) the signal holds [`Viewport::FALLBACK`]
/// until someone writes to it — tests set real values with
/// `viewport().set(...)`.
///
/// # Example
///
/// ```ignore
/// fn my_layout() -> View {
///     if viewport().get().width > 800.0 {
///         hstack([sidebar(), content()]).into()
///     } else {
///         vstack([content()]).into()
///     }
/// }
/// ```
pub fn viewport() -> Signal<Viewport> {
    window_scope::with_ambient(|ambient| ambient.viewport.clone())
}

pub mod scroll_registry;
pub use scroll_registry::{
    BarFade, ExtentSource, ScrollContainer, ThumbDrive, register_scroll_container,
    scroll_container_signal,
};

use lumina::Signal;

pub(crate) struct SlotBoundsEntry {
    signal: Signal<u64>,
    slot_keys: Vec<String>,
    bounds: Vec<(f32, f32)>,
}

/// Whether `key` had an active size spring after the most recent layout pass.
pub(crate) fn is_size_animating_key(key: &str) -> bool {
    window_scope::with_ambient(|ambient| ambient.animating_size_keys.borrow().contains(key))
}

/// Registers a bar's slot keys for post-layout measurement and returns the last
/// measured `(relative_x, width)` for each slot when available.
///
/// Tracks an internal revision signal that bumps only when the measured slots
/// change by more than half a pixel (initial layout or container resize), so
/// steady-state frames pay zero extra rebuilds.
pub(crate) fn register_slot_bounds(
    bar_key: &str,
    slot_keys: Vec<String>,
) -> Option<Vec<(f32, f32)>> {
    let (signal, cached) = window_scope::with_ambient(|ambient| {
        let mut map = ambient.measured_slots.borrow_mut();
        let entry = map
            .entry(bar_key.to_string())
            .or_insert_with(|| SlotBoundsEntry {
                signal: Signal::new(0),
                slot_keys: Vec::new(),
                bounds: Vec::new(),
            });
        let count_changed = entry.slot_keys.len() != slot_keys.len();
        entry.slot_keys = slot_keys;
        if count_changed {
            entry.bounds.clear();
        }
        let cached = if entry.bounds.len() == entry.slot_keys.len() && !entry.bounds.is_empty() {
            Some(entry.bounds.clone())
        } else {
            None
        };
        (entry.signal.clone(), cached)
    });
    // Tracked read so the one-time initial layout measurement (or a container
    // resize) refreshes the sliding indicator's target slot geometry.
    let _ = signal.get();
    cached
}

/// Registers `signal` to receive the laid-out size of the view keyed `view_key`,
/// refreshed by [`apply_measured_sizes`] after every layout.
///
/// A widget that fills its container can't know its own size at build time —
/// layout resolves it one step later. It keys the view, registers a size signal
/// here, and reads that signal back to size itself; the value settles on the
/// next frame. A virtualized list learns its height this way to decide which
/// rows to build; a grid learns its width to decide how many columns fit.
///
/// The signal has to outlive the build that registers it, so hold it in the
/// widget's state object: a fresh signal each build would oscillate between the
/// seed and the measurement forever.
pub fn register_measured_size(view_key: impl Into<String>, signal: &Signal<Viewport>) {
    window_scope::with_ambient(|ambient| {
        ambient
            .measured_sizes
            .borrow_mut()
            .insert(view_key.into(), signal.clone());
    });
}

/// Finds the tree (either `tree` itself or one of its overlays) that contains
/// `key`, returning that tree alongside the view's ID and laid-out bounds.
pub(crate) fn find_tree_with_key<'a>(
    tree: &'a lumina::ViewTree,
    key: &str,
) -> Option<(&'a lumina::ViewTree, lumina::ViewId, lumina::Rect)> {
    if let Some((id, rect)) = tree.view_by_key(key) {
        return Some((tree, id, rect));
    }
    for overlay in tree.overlays() {
        if let Some(found) = find_tree_with_key(&overlay.tree, key) {
            return Some(found);
        }
    }
    None
}

/// Pushes each registered view's laid-out size into its signal. The app runner
/// calls this once per frame, after layout. Keys absent from the tree (and its
/// overlays) are skipped, so a stale registration is inert. Entries are cloned
/// out before updating: a `set` runs dependent effects synchronously, which may
/// rebuild and re-register — that must not run while the registry is borrowed.
pub fn apply_measured_sizes(tree: &lumina::ViewTree) {
    let _ = apply_measured_sizes_with_dirty(tree);
}

/// Same as [`apply_measured_sizes`], returning `true` when any measured size,
/// slot-bar geometry, or estimated virtual-list row height changed this frame
/// (so manual overlays that don't build inside a reactive effect still schedule
/// a follow-up frame to pick up the freshly measured bounds).
pub(crate) fn apply_measured_sizes_with_dirty(tree: &lumina::ViewTree) -> bool {
    let (dirty, _) = apply_measured_sizes_inner(tree);
    dirty
}

/// Like [`apply_measured_sizes_with_dirty`], and immediately snaps the tree's
/// scroll offsets for any virtualized list whose scroll position was
/// anchor-compensated so visible rows stay stationary even on the current frame.
#[cfg(any(feature = "app-runner", feature = "test-harness", test))]
pub(crate) fn apply_measured_sizes_and_sync(tree: &mut lumina::ViewTree) -> bool {
    let (dirty, shifted_keys) = apply_measured_sizes_inner(tree);
    for viewport_key in shifted_keys {
        crate::scroll_registry::snap_container_by_key(tree, &viewport_key);
    }
    dirty
}

/// Clears thread-local post-layout measurement registries (`MEASURED_SIZES` and
/// `MEASURED_SLOTS`) when tearing down an isolated test harness.
#[cfg(feature = "test-harness")]
pub(crate) fn clear_measured_registries() {
    window_scope::with_ambient(|ambient| {
        ambient.measured_sizes.borrow_mut().clear();
        ambient.measured_slots.borrow_mut().clear();
        ambient.animating_size_keys.borrow_mut().clear();
    });
}

fn apply_measured_sizes_inner(tree: &lumina::ViewTree) -> (bool, Vec<String>) {
    let mut any_changed = false;

    window_scope::with_ambient(|ambient| {
        let mut keys = ambient.animating_size_keys.borrow_mut();
        keys.clear();
        tree.collect_animating_size_keys(&mut keys);
    });

    // Collect only entries whose laid-out size actually changed so steady-state
    // frames allocate nothing while still releasing the registry borrow before
    // `signal.set(...)` runs synchronous effects that may re-register keys.
    let mut size_updates: Vec<(Signal<Viewport>, Viewport)> = Vec::new();
    window_scope::with_ambient(|ambient| {
        for (key, signal) in ambient.measured_sizes.borrow().iter() {
            if let Some((_, _, rect)) = find_tree_with_key(tree, key) {
                let current = signal.get_untracked();
                // Half a pixel: layout jitters below that and a set would rebuild
                // every frame for a size nobody can see change.
                if (current.width - rect.width).abs() > 0.5
                    || (current.height - rect.height).abs() > 0.5
                {
                    size_updates.push((
                        signal.clone(),
                        Viewport {
                            width: rect.width,
                            height: rect.height,
                        },
                    ));
                }
            }
        }
    });
    for (signal, viewport) in size_updates {
        any_changed = true;
        signal.set(viewport);
    }

    let mut slot_bumps: Vec<Signal<u64>> = Vec::new();
    window_scope::with_ambient(|ambient| {
        for (bar_key, entry) in ambient.measured_slots.borrow_mut().iter_mut() {
            let Some((owner_tree, _, bar_rect)) = find_tree_with_key(tree, bar_key) else {
                continue;
            };
            if entry.slot_keys.is_empty() {
                continue;
            }
            let mut complete = true;
            let mut changed = entry.bounds.len() != entry.slot_keys.len();
            for (i, slot_key) in entry.slot_keys.iter().enumerate() {
                if let Some((_, rect)) = owner_tree.view_by_key(slot_key) {
                    let rx = rect.x - bar_rect.x;
                    let rw = rect.width;
                    if !changed {
                        let (ax, aw) = entry.bounds[i];
                        if (ax - rx).abs() > 0.5 || (aw - rw).abs() > 0.5 {
                            changed = true;
                        }
                    }
                } else {
                    complete = false;
                    break;
                }
            }
            if !complete || !changed {
                continue;
            }
            entry.bounds.clear();
            entry.bounds.reserve(entry.slot_keys.len());
            for slot_key in &entry.slot_keys {
                if let Some((_, rect)) = owner_tree.view_by_key(slot_key) {
                    entry.bounds.push((rect.x - bar_rect.x, rect.width));
                }
            }
            slot_bumps.push(entry.signal.clone());
        }
    });
    if !slot_bumps.is_empty() {
        any_changed = true;
    }
    for sig in slot_bumps {
        sig.set(sig.get_untracked().wrapping_add(1));
    }

    let (vlist_changed, shifted_keys) = widgets::apply_measured_row_heights(tree);
    any_changed |= vlist_changed;

    (any_changed, shifted_keys)
}

// ---------------------------------------------------------------------------
// Build Phase Profiling (per-window accumulator)
// ---------------------------------------------------------------------------

/// Records a named phase duration from inside a build closure.
///
/// Build closures run inside an `Effect` and don't have access to the
/// renderer's profiler. When the `profiler` feature is enabled, this pushes
/// the measurement into a per-window accumulator that the app runner drains
/// and feeds into the profiler's span collector. When the `profiler` feature
/// is disabled, this compiles to a zero-cost no-op so callers never need
/// `#[cfg(feature = "profiler")]` guards around instrumentation calls.
///
/// Labels must be `&'static str` to match the profiler's zero-allocation API.
///
/// # Example
///
/// ```ignore
/// let start = web_time::Instant::now();
/// let content = self.render_node(root, theme);
/// lumina_ui::record_build_phase("canvas:render_tree", start.elapsed());
/// ```
#[inline]
pub fn record_build_phase(label: &'static str, duration: std::time::Duration) {
    #[cfg(feature = "profiler")]
    window_scope::with_ambient(|ambient| {
        ambient.build_phases.borrow_mut().push((label, duration));
    });
    #[cfg(not(feature = "profiler"))]
    {
        let _ = (label, duration);
    }
}

/// Drains all recorded build phases.
///
/// Called by the app runner after `apply_pending_view()`. Returns the
/// accumulated phases so they can be fed to
/// `profiler.record_phase(label, duration)`.
#[cfg(feature = "profiler")]
pub fn drain_build_phases() -> Vec<(&'static str, std::time::Duration)> {
    window_scope::with_ambient(|ambient| ambient.build_phases.borrow_mut().drain(..).collect())
}

// ---------------------------------------------------------------------------
// Pending standard commands (responder chain queue)
// ---------------------------------------------------------------------------

/// Enqueues a [`StandardCommand`](lumina::StandardCommand) to be dispatched
/// through the focused view's responder chain and then to
/// [`AppBuilder::on_command`](crate::AppBuilder::on_command).
///
/// Used by [`edit_menu()`] and custom menu or toolbar actions so editing
/// commands target whichever text input, text area, number input, selectable
/// text, list, table, or document currently holds focus.
pub fn dispatch_command(command: lumina::StandardCommand) {
    window_scope::with_ambient(|ambient| {
        ambient.pending_commands.borrow_mut().push(command);
    });
    component::request_redraw();
}

/// Drains all commands queued via [`dispatch_command`] in FIFO order.
#[cfg(any(feature = "app-runner", feature = "test-harness", test))]
pub(crate) fn drain_pending_commands() -> Vec<lumina::StandardCommand> {
    window_scope::with_ambient(|ambient| ambient.pending_commands.borrow_mut().drain(..).collect())
}

/// Enqueues a registered [`ActionId`] to run its [`AppBuilder::action`] handler
/// on the UI thread.
///
/// Works from command palettes, toolbars, menu items, and event handlers even
/// when the action currently has no keyboard shortcut bound.
#[cfg(feature = "app-runner")]
pub fn dispatch_action(id: ActionId) {
    window_scope::with_ambient(|ambient| {
        ambient.pending_actions.borrow_mut().push(id);
    });
    component::request_redraw();
}

/// Drains all action IDs queued via [`dispatch_action`] in FIFO order.
#[cfg(feature = "app-runner")]
pub(crate) fn drain_pending_actions() -> Vec<ActionId> {
    window_scope::with_ambient(|ambient| ambient.pending_actions.borrow_mut().drain(..).collect())
}

// ---------------------------------------------------------------------------
// Post-build animation sync callbacks
// ---------------------------------------------------------------------------

pub(crate) type AnimSyncFn = Box<dyn Fn(&mut lumina::InteractionContext)>;

/// Registers a callback to run after each UI rebuild.
///
/// Widgets call this during `build()` to sync animation state (e.g., toggle
/// knob position) without leaking internal keys into user code.
pub fn register_post_build(f: impl Fn(&mut lumina::InteractionContext) + 'static) {
    window_scope::with_ambient(|ambient| {
        ambient.post_build_callbacks.borrow_mut().push(Box::new(f));
    });
}

/// Starts a frame's build: resets every generated-key counter and collects
/// the per-menu caches no build touched during the previous frame.
///
/// The app runner calls this once, before the main tree builds. The
/// overlay resolver, which builds each overlay's content later in the same
/// frame, calls [`reset_build_counters`] instead so those caches keep what
/// the main build and earlier overlays touched.
pub fn reset_build_ids() {
    reset_build_counters();
    #[cfg(feature = "overlays")]
    widgets::menu::gc_menu_caches();
    widgets::rotatable::gc_rotatable_caches();
    widgets::gc_uncontrolled_caches();
}

/// Resets the generated-key counters (widget keys, overlay keys, menu ids)
/// so a build produces deterministic keys, without touching any cache.
pub fn reset_build_counters() {
    #[cfg(feature = "overlays")]
    {
        overlay::registration::reset_overlay_keys();
        widgets::menu::reset_menu_ids();
    }
    widgets::reset_widget_keys();
}

/// Runs all registered post-build callbacks, then clears them.
///
/// Called by the app runner after `set_root()`.
pub fn run_post_build(ctx: &mut lumina::InteractionContext) {
    let callbacks: Vec<_> = window_scope::with_ambient(|ambient| {
        ambient
            .post_build_callbacks
            .borrow_mut()
            .drain(..)
            .collect()
    });
    for cb in &callbacks {
        cb(ctx);
    }
    widgets::sync_focus_visibility(ctx);
}

pub use widgets::sync_focus_visibility;

/// Library version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod prelude {
    //! Convenient imports for common usage.
    //!
    //! ```ignore
    //! use lumina_ui::prelude::*;
    //! ```

    pub use crate::{
        Alert,
        AlertVariant,
        Alignment,
        Badge,
        BadgeVariant,
        Breadcrumb,
        Button,
        ButtonVariant,
        Calendar,
        CalendarLocale,
        CalendarRangeStyle,
        CalendarState,
        CalendarTheme,
        CalendarView,
        Canvas,
        Checkbox,
        Chip,
        CivilDate,
        CodeEditor,
        CodeEditorState,
        CodeEditorTheme,
        ColorPicker,
        ContextMenuTheme,
        ControlSize,
        ControlSizeMetrics,
        DateRange,
        DiagnosticSeverity,
        Dialog,
        DialogShell,
        Divider,
        DragPreview,
        Draggable,
        DropZone,
        EditorDiagnostic,
        Email,
        // Navigation runtime
        EntryScope,
        FieldRule,
        FnHighlighter,
        ForeignViewport,
        FormLayout,
        FrostedTheme,
        GlassTheme,
        GutterMarker,
        GutterMarkerKind,
        HStack,
        HighContrastTheme,
        Hsl,
        Hsv,
        Icon,
        IconButton,
        IconSet,
        IconSource,
        Image,
        InteractiveSurface,
        LabelView,
        ListDetail,
        ListItem,
        ListState,
        ListView,
        MarkdownTheme,
        MaxLength,
        MinLength,
        NavEntry,
        NavPath,
        NavTransition,
        NavTransitionSpec,
        NavigationStack,
        NumberInput,
        NumberInputState,
        ObsidianTheme,
        PageContainer,
        Panel,
        PanelVariant,
        Pattern,
        PopAttempt,
        PopSource,
        ProgressBar,
        RadioButton,
        RadioGroup,
        Radius,
        Required,
        ResolvedSyntaxPalette,
        RichLabel,
        RowExtent,
        ScrollAlign,
        ScrollAxis,
        ScrollController,
        ScrollState,
        ScrollToStep,
        ScrollViewBuilder,
        ScrollbarConfig,
        ScrollbarGutter,
        ScrollbarState,
        SegmentedControl,
        SegmentedControlStyle,
        SegmentedControlTheme,
        SelectableText,
        SelectableTextState,
        SelectionState,
        SharedTransition,
        ShortcutLabel,
        ShortcutOverlay,
        Slider,
        SortDirection,
        Space,
        Spacer,
        Spinner,
        SplitDirection,
        SplitView,
        StateStore,
        StatusBar,
        SyntaxHighlighter,
        SyntaxPalette,
        Table,
        TableColumn,
        Tabs,
        TextArea,
        TextColorRole,
        TextFieldState,
        TextInput,
        ThemeColorRole,
        ThemeContext,
        TintedSurface,
        Toast,
        ToastVariant,
        Toggle,
        TreeNode,
        TreeView,
        VStack,
        ValidationResult,
        ValidationRule,
        ValidationState,
        ValidationTrigger,
        Viewport,
        ViewportEvent,
        ViewportMagnifyEvent,
        ViewportResizeEvent,
        ViewportScrollEvent,
        VirtualListState,
        Weekday,
        WidgetIcons,
        YearMonth,
        ZStack,
        // Responsive
        adaptive,
        alert,
        alert_dialog,
        badge,
        breadcrumb,
        // View-based widgets
        button,
        calendar,
        canvas,
        checkbox,
        chip,
        code_editor,
        collapsible,
        color_picker,
        columns,
        // Component primitive
        component,
        component_state,
        confirm_dialog,
        current_control_size,
        dialog_shell,
        divider,
        drag_preview,
        draggable,
        drop_zone,
        fn_highlighter,
        foreign_viewport,
        form,
        // Theming
        frosted_palette,
        glass_dark_palette,
        glass_palette,
        high_contrast_palette,
        hstack,
        icon,
        icon_button,
        image,
        input_dialog,
        interactive_surface,
        label,
        list_detail,
        list_view,
        number_input,
        obsidian_palette,
        page,
        panel,
        progress_bar,
        radio_button,
        radio_group,
        rich_label,
        scroll_view,
        scroll_view_static,
        segmented_control,
        segmented_control_controlled,
        segmented_control_static,
        // Shared-element (hero) transitions
        shared_transition,
        shortcut_label,
        shortcut_overlay,
        slider,
        spacer,
        spinner,
        split_view,
        status_bar,
        system_monospace_font_family,
        table,
        tabs,
        text_area,
        text_input,
        tinted_surface,
        titlebar_clearance,
        toast,
        toggle,
        toggle_knob_key,
        transition_group,
        tree_view,
        viewport,
        virtual_list,
        // Layout helpers
        vstack,
        width_class,
        with_control_size,
        with_dark_theme,
        with_light_theme,
        with_theme,
        zstack,
    };

    // Responsive size classes
    pub use crate::{Adaptive, Breakpoints, SizeClass, set_breakpoints};

    // Theme serialization
    #[cfg(feature = "serde")]
    pub use crate::{CustomTheme, ShadowScale, ThemeConfig, ThemeError};

    // Opt-in Markdown renderer
    #[cfg(feature = "markdown")]
    pub use crate::{Markdown, markdown};

    // Overlay system
    #[cfg(feature = "overlays")]
    pub use crate::{
        Backdrop, Combobox, ComboboxFilter, ComboboxOption, ComboboxState, CommandItem,
        CommandPalette, CommandPaletteState, ContextMenu, ContextMenuRegistration, DatePicker,
        DatePickerState, Detent, DrawerEdge, Dropdown, DropdownRegistration, Floating,
        FloatingRegistration, FuzzyMatch, Menu, MenuBar, MenuBarDirection, MenuBarItem, MenuButton,
        MenuEntry, MenuItem, Modal, ModalBackdrop, MultiCombobox, MultiComboboxChipMode,
        MultiComboboxEntry, MultiComboboxState, OverlayLayer, OverlayRegistration, OverlayResolver,
        PresentExt, Presentation, PresentationRegistration, Presented, Select, SelectOption,
        SelectState, SidebarLayout, StandardResolver, Toolbar, ToolbarItem, Tooltip,
        TooltipContent, TooltipRegistration, UserDismissReason, combobox, combobox_items,
        combobox_option, combobox_static, command_palette, date_picker, edit_menu,
        edit_menu_entries, fuzzy_match, menu, menu_bar, menu_bar_item, menu_button, menu_item,
        menu_section, menu_separator, multi_combobox, multi_combobox_items, multi_combobox_static,
        select, select_items, select_items_with_state, select_option, select_with_state,
        sidebar_layout, toolbar,
    };

    // Toast host (system around the toast card)
    #[cfg(feature = "svg")]
    pub use crate::EmbeddedIconSet;
    #[cfg(all(feature = "overlays", feature = "toast"))]
    pub use crate::ToastLayerExt;
    #[cfg(feature = "toast")]
    pub use crate::{MAX_VISIBLE_TOASTS, ToastHost, ToastId, ToastPosition};

    // Ambient timer
    pub use crate::{current_timer, set_timer};

    // Ambient layout direction
    pub use crate::{current_direction, with_direction, with_resolved_direction};

    // Ambient display preferences
    pub use crate::{
        preference_overrides, preferences, set_preference_overrides, system_preferences,
        toggle_color_scheme,
    };

    // Standard responder-chain commands & action dispatch
    #[cfg(feature = "app-runner")]
    pub use crate::dispatch_action;
    pub use crate::dispatch_command;
    pub use lumina::StandardCommand;

    // Native desktop file dialogs (opt-in `file-dialogs` feature)
    #[cfg(all(
        feature = "file-dialogs",
        not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
    ))]
    pub use crate::{FileDialog, FileDialogConfig, FileFilter};

    #[cfg(all(feature = "app-runner", feature = "overlays"))]
    pub use crate::MenuBarStyle;
    #[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
    pub use crate::{
        AppContext, ClosePolicy, ForeignTextureUpdater, MainThreadSender, SignalSender, WindowId,
        WindowManager, WindowSpec,
    };
    #[cfg(all(feature = "app-runner", target_arch = "wasm32"))]
    pub use crate::{
        AppContext, ClosePolicy, ForeignTextureUpdater, WindowId, WindowManager, WindowSpec,
    };

    // Re-export commonly used lumina types
    pub use lumina::{
        AndroidSharePayload,
        BlendSpace, // Compositing color space (see AppBuilder::blend_space)
        CanvasContext,
        CanvasFormat,
        Color,
        ColorGamut, // Output surface color gamut (see AppBuilder::color_gamut)
        Computed,
        ContentFit,
        CursorStyle,
        Direction,
        DragData,
        DragOperation,
        DragState,
        Effect,
        EventResult,
        Filter, // Box-shadow stacks & layer filters (ButtonSurface)
        FlexWrap,
        FontFeature,
        FontFeatures,
        FontVariation,
        FontVariations,
        ForeignTextureError,
        ForeignTextureId,
        GlyphContrast, // Platform contrast and gamma curve on text coverage (see AppBuilder::glyph_contrast)
        GlyphDilation, // Whether text is drawn heavier than its outlines (see AppBuilder::glyph_dilation)
        GlyphHinting,  // Whether text fits the pixel grid (see AppBuilder::glyph_hinting)
        GpuCanvas,
        GpuCanvasId,
        HapticKind,
        Key,
        KeyEvent,
        LinkedSignal,
        LoopMode,
        MacosTitlebarStyle,
        MacosUtilityWindow,
        MacosVibrancy,
        MacosVibrancyMaterial,
        MacosVibrancyState,
        MacosWindowChrome,
        MacosWindowLevel,
        MaskFit,
        MaskMode,
        MobileDocumentPickerConfig,
        MobilePhotoResult,
        MobilePickerResult,
        Modifier,
        Notification,
        NotificationError,
        OptionField,
        OutboundDragItem,
        OutboundDragPayload,
        Owner,
        PathSegment,
        PointerEvent,
        Quad,
        ResolvedDirection,
        Resource,
        ResourceState,
        RichClipboardPayload,
        ScrollKeyframes,
        ScrollSource,
        ScrollTimeline, // Scroll-driven styles
        Shadow,
        ShareItem,
        Shortcut,
        ShortcutRegistry, // Keyboard shortcuts
        Signal,
        SpellChecker,
        SpellRange,
        Store,
        StoreField,
        StorePath,
        Style,
        StyleOverride, // Drag-and-drop
        TextureMaskConfig,
        TimelineAxis,
        TimerHandle,
        Transition, // Animation timing presets
        UnderlineStyle,
        VariationTag,
        View,
        ViewRange,
        ViewTree,
        batch,
        clone,
        create_root,
        drain_async_tasks,
        effect,
        linked_signal,
        memo,
        on_cleanup,
        send_notification,
        trigger_haptic,
        untrack,
    };

    // Pure-Rust vector PDF export (requires `pdf` feature)
    #[cfg(all(feature = "pdf", not(target_arch = "wasm32")))]
    pub use crate::write_view_tree_to_pdf;
    #[cfg(feature = "pdf")]
    pub use crate::{
        DEFAULT_PDF_SCALE, PdfDocument, PdfExportError, PdfExportOptions, PdfFitMode, PdfMargins,
        PdfMetadata, PdfPageSize, export_themed_view_to_pdf, export_view, export_view_tree,
    };

    // Compositor bridge — Material system & renderer access
    pub use lumina::{
        BackdropConfig,
        DisplacementShape,
        Frame,
        Gradient, // Multi-stop gradient builder (Tier 3)
        LightingMode,
        Material,
        QuadMaterial,
        RenderLayer,
        Renderer,
        SurfaceEffect,
    };
}

#[cfg(test)]
mod viewport_tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    // Each #[test] runs on its own thread, so the thread-local ambient is
    // fresh per test — writes here cannot leak into other tests.

    #[test]
    fn holds_fallback_until_written() {
        assert_eq!(viewport().get(), Viewport::FALLBACK);
    }

    #[test]
    fn accessor_returns_the_same_signal() {
        viewport().set(Viewport {
            width: 500.0,
            height: 900.0,
        });
        assert_eq!(viewport().get().width, 500.0);
    }

    #[test]
    fn build_effects_track_the_viewport() {
        let runs = Rc::new(Cell::new(0));
        let _effect = lumina::Effect::new({
            let runs = runs.clone();
            move || {
                let _ = viewport().get();
                runs.set(runs.get() + 1);
            }
        });
        assert_eq!(runs.get(), 1); // ran immediately, tracked the signal

        viewport().set(Viewport {
            width: 1200.0,
            height: 800.0,
        });
        assert_eq!(runs.get(), 2); // resize re-runs the build

        // An identical size is skipped by Signal::set's PartialEq gate —
        // no rebuild storm from duplicate Resized events.
        viewport().set(Viewport {
            width: 1200.0,
            height: 800.0,
        });
        assert_eq!(runs.get(), 2);
    }
}

#[cfg(test)]
mod text_geometry_tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn geometry(origin_y: f32, rows: Vec<Vec<(f32, usize)>>) -> TextHitCache {
        let mut cache = TextHitCache::default();
        cache.text_origin = [0.0, origin_y];
        cache.rows = rows;
        cache.line_height = 20.0;
        cache
    }

    fn publish(key: &str, cache: TextHitCache) {
        set_text_hit_cache(HashMap::from([(key.to_string(), cache)]));
    }

    /// An effect that reads `key`'s row count, and how many times it ran.
    fn reader(key: &'static str) -> (lumina::Effect, Rc<Cell<usize>>) {
        let runs = Rc::new(Cell::new(0));
        let effect = lumina::Effect::new({
            let runs = runs.clone();
            move || {
                let _ = with_text_geometry(key, |layout| layout.rows.len());
                runs.set(runs.get() + 1);
            }
        });
        (effect, runs)
    }

    #[test]
    fn a_reader_reruns_when_rows_change_and_not_when_the_text_only_moves() {
        publish("field", geometry(0.0, vec![vec![(0.0, 0), (10.0, 1)]]));
        let (_effect, runs) = reader("field");
        assert_eq!(runs.get(), 1);

        publish("field", geometry(300.0, vec![vec![(0.0, 0), (10.0, 1)]]));
        assert_eq!(runs.get(), 1, "an ancestor scrolling moves the origin only");

        publish(
            "field",
            geometry(300.0, vec![vec![(0.0, 0), (10.0, 1)], vec![(0.0, 2)]]),
        );
        assert_eq!(runs.get(), 2, "a new row re-runs the reader");
    }

    #[test]
    fn a_reader_of_text_not_yet_laid_out_runs_when_it_appears() {
        set_text_hit_cache(HashMap::new());
        let (_effect, runs) = reader("later");
        assert_eq!(with_text_geometry("later", |_| ()), None);

        publish("later", geometry(0.0, vec![vec![(0.0, 0)]]));
        assert_eq!(runs.get(), 2);
        assert_eq!(
            with_text_geometry("later", |layout| layout.rows.len()),
            Some(1)
        );
    }

    #[test]
    fn another_keys_change_leaves_a_reader_alone() {
        publish("mine", geometry(0.0, vec![vec![(0.0, 0)]]));
        let (_effect, runs) = reader("mine");
        set_text_hit_cache(HashMap::from([
            ("mine".to_string(), geometry(0.0, vec![vec![(0.0, 0)]])),
            (
                "other".to_string(),
                geometry(0.0, vec![vec![(0.0, 0), (9.0, 1)]]),
            ),
        ]));
        assert_eq!(runs.get(), 1);
    }

    /// An effect that reads `key`'s window-space caret rect, and how many times it ran.
    fn caret_reader(
        key: &'static str,
        byte_offset: usize,
    ) -> (
        lumina::Effect,
        Rc<Cell<usize>>,
        Rc<Cell<Option<lumina::Rect>>>,
    ) {
        let runs = Rc::new(Cell::new(0));
        let last_rect = Rc::new(Cell::new(None));
        let effect = lumina::Effect::new({
            let runs = runs.clone();
            let last_rect = last_rect.clone();
            move || {
                last_rect.set(text_caret_rect(key, byte_offset));
                runs.set(runs.get() + 1);
            }
        });
        (effect, runs, last_rect)
    }

    #[test]
    fn sync_from_empty_to_empty_is_noop() {
        set_text_hit_cache(HashMap::new());
        let empty = HashMap::new();
        sync_text_hit_cache_from(&empty);
        window_scope::with_ambient(|a| {
            assert!(a.text_hit_cache.borrow().is_empty());
            assert!(a.text_geometry_revisions.borrow().is_empty());
            assert!(a.text_origin_revisions.borrow().is_empty());
        });
    }

    #[test]
    fn sync_from_in_place_tracks_origin_rows_and_removal() {
        set_text_hit_cache(HashMap::new());
        let make_cache = |origin: [f32; 2], rows, row_bounds| {
            let mut c = TextHitCache::default();
            c.text_origin = origin;
            c.rows = rows;
            c.row_bounds = row_bounds;
            c.line_height = 20.0;
            c
        };
        let initial = HashMap::from([(
            "field".to_string(),
            make_cache(
                [10.0, 20.0],
                vec![vec![(0.0, 0), (8.0, 1)]],
                vec![(0.0, 20.0)],
            ),
        )]);
        sync_text_hit_cache_from(&initial);

        let (_geom_effect, geom_runs) = reader("field");
        let (_caret_effect, caret_runs, last_caret) = caret_reader("field", 1);
        assert_eq!(geom_runs.get(), 1);
        assert_eq!(caret_runs.get(), 1);
        assert_eq!(
            last_caret.get(),
            Some(lumina::Rect::new(18.0, 20.0, 1.0, 20.0))
        );

        let rows_ptr =
            window_scope::with_ambient(|a| a.text_hit_cache.borrow()["field"].rows.as_ptr());
        let bounds_ptr =
            window_scope::with_ambient(|a| a.text_hit_cache.borrow()["field"].row_bounds.as_ptr());

        // Identical frame: neither revision wakes, existing Vec buffers stay in place.
        sync_text_hit_cache_from(&initial);
        assert_eq!(geom_runs.get(), 1);
        assert_eq!(caret_runs.get(), 1);
        assert_eq!(
            window_scope::with_ambient(|a| a.text_hit_cache.borrow()["field"].rows.as_ptr()),
            rows_ptr
        );

        // Scroll-only origin shift: wakes caret reader without waking geometry reader
        // and updates text_origin in place without cloning row buffers.
        let scrolled = HashMap::from([(
            "field".to_string(),
            make_cache(
                [10.0, 120.0],
                vec![vec![(0.0, 0), (8.0, 1)]],
                vec![(0.0, 20.0)],
            ),
        )]);
        sync_text_hit_cache_from(&scrolled);
        assert_eq!(
            geom_runs.get(),
            1,
            "scroll must not wake with_text_geometry"
        );
        assert_eq!(caret_runs.get(), 2, "scroll must wake text_caret_rect");
        assert_eq!(
            last_caret.get(),
            Some(lumina::Rect::new(18.0, 120.0, 1.0, 20.0))
        );
        assert_eq!(
            window_scope::with_ambient(|a| a.text_hit_cache.borrow()["field"].rows.as_ptr()),
            rows_ptr,
            "origin-only sync must reuse existing rows allocation"
        );
        assert_eq!(
            window_scope::with_ambient(|a| a.text_hit_cache.borrow()["field"].row_bounds.as_ptr()),
            bounds_ptr,
            "origin-only sync must reuse existing row_bounds allocation"
        );

        // Row mutation: wakes both geometry and caret readers.
        let edited = HashMap::from([(
            "field".to_string(),
            make_cache(
                [10.0, 120.0],
                vec![vec![(0.0, 0), (8.0, 1)], vec![(0.0, 2)]],
                vec![(0.0, 20.0), (20.0, 20.0)],
            ),
        )]);
        sync_text_hit_cache_from(&edited);
        assert_eq!(geom_runs.get(), 2);
        assert_eq!(caret_runs.get(), 3);

        // Key removal: wakes both readers (which observe None and re-subscribe)
        // and prunes the cache entry; a subsequent empty sync prunes unused revisions
        // once effects are dropped.
        drop(_geom_effect);
        drop(_caret_effect);
        let (_rm_geom_effect, rm_geom_runs) = reader("ephemeral");
        let (_rm_caret_effect, rm_caret_runs, rm_caret) = caret_reader("ephemeral", 0);
        let with_ephemeral =
            HashMap::from([("ephemeral".to_string(), geometry(0.0, vec![vec![(0.0, 0)]]))]);
        sync_text_hit_cache_from(&with_ephemeral);
        assert_eq!(rm_geom_runs.get(), 2);
        assert_eq!(rm_caret_runs.get(), 2);
        assert!(rm_caret.get().is_some());

        let empty = HashMap::new();
        sync_text_hit_cache_from(&empty);
        assert_eq!(rm_geom_runs.get(), 3);
        assert_eq!(rm_caret_runs.get(), 3);
        assert_eq!(rm_caret.get(), None);
        assert!(window_scope::with_ambient(|a| a
            .text_hit_cache
            .borrow()
            .is_empty()));

        drop(_rm_geom_effect);
        drop(_rm_caret_effect);
        sync_text_hit_cache_from(&empty);
        assert!(window_scope::with_ambient(|a| a
            .text_geometry_revisions
            .borrow()
            .is_empty()));
        assert!(window_scope::with_ambient(|a| a
            .text_origin_revisions
            .borrow()
            .is_empty()));
    }
}

#[cfg(test)]
mod measured_size_tests {
    use super::*;
    use lumina::{Style, View, ViewTree};

    /// A tree holding one keyed box of the given size, laid out.
    fn laid_out(key: &str, width: f32, height: f32) -> ViewTree {
        let view = View::new()
            .key(key.to_string())
            .style(Style::new().width(width).height(height));
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(1000.0, 1000.0).expect("layout");
        tree
    }

    #[test]
    fn measures_both_axes() {
        let size = Signal::new(Viewport {
            width: 0.0,
            height: 0.0,
        });
        register_measured_size("pane", &size);

        apply_measured_sizes(&laid_out("pane", 320.0, 200.0));

        assert_eq!(size.get_untracked().width, 320.0);
        assert_eq!(size.get_untracked().height, 200.0);
    }

    #[test]
    fn a_key_absent_from_the_tree_is_inert() {
        let size = Signal::new(Viewport {
            width: 42.0,
            height: 42.0,
        });
        register_measured_size("gone", &size);

        apply_measured_sizes(&laid_out("still-here", 320.0, 200.0));

        assert_eq!(
            size.get_untracked(),
            Viewport {
                width: 42.0,
                height: 42.0,
            }
        );
    }

    /// Layout jitters below half a pixel, and a `set` there would rebuild
    /// every frame for a change nobody can see.
    #[test]
    fn a_sub_pixel_drift_does_not_write() {
        let size = Signal::new(Viewport {
            width: 320.3,
            height: 200.2,
        });
        register_measured_size("pane", &size);

        apply_measured_sizes(&laid_out("pane", 320.0, 200.0));

        assert_eq!(size.get_untracked().width, 320.3);
    }

    /// One axis moving is enough — a pane that only gets wider still reports.
    #[test]
    fn a_width_change_alone_writes() {
        let size = Signal::new(Viewport {
            width: 320.0,
            height: 200.0,
        });
        register_measured_size("pane", &size);

        apply_measured_sizes(&laid_out("pane", 640.0, 200.0));

        assert_eq!(size.get_untracked().width, 640.0);
    }

    #[test]
    fn prelude_clone_macro_reexport_works() {
        use crate::prelude::clone;
        let a = std::rc::Rc::new(10);
        let b = std::rc::Rc::new(32);
        let f = clone!([a, b => c], move || *a + *c);
        assert_eq!(f(), 42);
        assert_eq!(*a + *b, 42);
    }

    #[test]
    fn safe_area_insets_is_reactive_and_deduplicates_writes() {
        use lumina::api::SafeAreaInsets;
        use std::cell::Cell;
        use std::rc::Rc;

        set_safe_area_insets(SafeAreaInsets::ZERO);
        let runs = Rc::new(Cell::new(0usize));
        let observed = Rc::new(Cell::new(SafeAreaInsets::ZERO));
        let _effect = lumina::Effect::new({
            let runs = Rc::clone(&runs);
            let observed = Rc::clone(&observed);
            move || {
                runs.set(runs.get() + 1);
                observed.set(safe_area_insets());
            }
        });
        assert_eq!(runs.get(), 1);

        // Identical value must not re-run dependent build effects.
        set_safe_area_insets(SafeAreaInsets::ZERO);
        assert_eq!(runs.get(), 1);

        // Keyboard opening notifies dependents immediately.
        let kb = SafeAreaInsets {
            top: 59.0,
            right: 0.0,
            bottom: 328.0,
            left: 0.0,
        };
        set_safe_area_insets(kb);
        assert_eq!(runs.get(), 2);
        assert_eq!(observed.get(), kb);

        // Keyboard dismissing notifies dependents so bottom padding shrinks back.
        let dismissed = SafeAreaInsets {
            top: 59.0,
            right: 0.0,
            bottom: 34.0,
            left: 0.0,
        };
        set_safe_area_insets(dismissed);
        assert_eq!(runs.get(), 3);
        assert_eq!(observed.get(), dismissed);

        set_safe_area_insets(SafeAreaInsets::ZERO);
    }

    #[test]
    fn titlebar_clearance_is_reactive_sanitized_and_deduplicates_writes() {
        use std::cell::Cell;
        use std::rc::Rc;

        set_titlebar_clearance(0.0);
        let runs = Rc::new(Cell::new(0usize));
        let observed = Rc::new(Cell::new(0.0_f32));
        let _effect = lumina::Effect::new({
            let runs = Rc::clone(&runs);
            let observed = Rc::clone(&observed);
            move || {
                runs.set(runs.get() + 1);
                observed.set(titlebar_clearance());
            }
        });
        assert_eq!(runs.get(), 1);
        assert_eq!(observed.get(), 0.0);

        // Duplicate, negative, and non-finite writes normalize to 0.0 and deduplicate.
        set_titlebar_clearance(0.0);
        set_titlebar_clearance(-12.0);
        set_titlebar_clearance(f32::NAN);
        set_titlebar_clearance(f32::INFINITY);
        assert_eq!(runs.get(), 1);

        // Activating a unified titlebar notifies dependents immediately.
        set_titlebar_clearance(78.0);
        assert_eq!(runs.get(), 2);
        assert_eq!(observed.get(), 78.0);

        // Identical clearance deduplicates.
        set_titlebar_clearance(78.0);
        assert_eq!(runs.get(), 2);

        // Entering fullscreen or clearing chrome collapses back to 0.0.
        set_titlebar_clearance(0.0);
        assert_eq!(runs.get(), 3);
        assert_eq!(observed.get(), 0.0);
    }

    #[cfg(feature = "pdf")]
    #[test]
    fn export_themed_view_to_pdf_produces_valid_vector_pdf() {
        use crate::layout::{label, vstack};
        use crate::widgets::{badge, panel};

        let ui = panel().build(vec![
            vstack([
                label("Quarterly Summary").title().build(),
                label("$42,810.00").tabular_nums().build(),
                badge("Verified").build(),
            ])
            .build(),
        ]);

        let opts = PdfExportOptions::build(|o| {
            o.page_size = PdfPageSize::Letter;
            o.margins = PdfMargins::uniform(36.0);
            o.fit_mode = PdfFitMode::FitToPage;
            o.compress = false;
        });
        let bytes = export_themed_view_to_pdf(ui, 600.0, 400.0, &opts).expect("themed pdf");
        assert!(bytes.starts_with(b"%PDF-1.7\n"));
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/MediaBox [0 0 612 792]"));
        assert!(text.contains("%%EOF"));
    }
}

#[cfg(test)]
mod rtl_tests;
