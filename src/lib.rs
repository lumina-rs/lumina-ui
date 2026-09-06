//! # Lumina UI
//!
//! Production-ready UI widgets built on the [Lumina](https://github.com/example/lumina) compositor.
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
//!     label("Welcome!")
//!         .font_size(24.0)
//!         .color(frosted_palette::TEXT_PRIMARY)
//!         .build(),
//!
//!     button("Click me")
//!         .variant(ButtonVariant::Primary)
//!         .build()
//!         .on_click(|| {}),
//! ])
//! .gap(16.0)
//! .padding(32.0)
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
//!         Material::glass_regular()
//!             .dynamic_lighting(LightingMode::Cursor, 0.4)
//!     ));
//! ```
//!
//! See the `effects_showcase` example and [`Material`] docs for the full
//! effects catalog.

#![warn(missing_docs)]
#![warn(clippy::all)]
#![deny(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::expect_used))]
#![cfg_attr(not(test), deny(clippy::panic))]

// Construction-time developer diagnostics (warn_once! macro)
mod diagnostics;

// Animation utilities
pub mod animation;
pub use animation::{Animated, AnimationGroup, GroupMode, Interpolate, Spring, Spring2D, Tween};

// Theming system
pub mod theme;
pub use theme::{
    AquaTheme, ButtonOrder, ButtonSurface, ControlPlacement, ControlShape, Density, DialogTheme,
    DragTheme, ElevationStyle, EmberTheme, FocusIndicatorStyle, FrostedTheme, GlassTheme, Gloss,
    HighContrastTheme, HighlightAnchor, InteractionFeedback, MotionProfile, ObsidianTheme,
    ScrollOverscroll, SeparatorStyle, ShadowLevel, ShadowPreset, SolsticeTheme, SpinnerStyle,
    StyledText, SurfaceHighlight, SurfaceLabel, TextDensity, TextFieldVariant, TextStyle, TextTier,
    TextTierStyle, TextWeightRole, ThemeContext, TypeRamp, TypeScale, VistaTheme, aqua_palette,
    ember_palette, frosted_palette, glass_palette, high_contrast_palette, obsidian_palette,
    solstice_palette, system_font_family, tonal_surface, vista_palette,
};
#[cfg(feature = "overlays")]
pub use theme::{ContextMenuTheme, PopoverTheme};

// Component primitive (isolated rebuild scope)
pub mod component;
pub use component::{component, process_partial_updates, sync_components};

// Navigation runtime (route stack + per-entry state)
pub mod back;
pub use back::{BackHandlerRegistration, dispatch_back};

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
#[cfg(feature = "app-runner")]
pub use app::{AppBuilder, AppContext, AppRunError, SetupContext, app};
#[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
pub use app::{FileDropEvent, MainThreadSender};

// Layout helpers
pub mod layout;
pub use layout::{
    Divider, FormLayout, HStack, Label as LabelView, ListDetail, PageContainer, ResponsiveGrid,
    Spacer, VStack, Viewport, ZStack, divider, field, form, hstack, label, list_detail, page,
    responsive_grid, section, spacer, vstack, zstack,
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
pub use widgets::validation::{
    self, Email, MaxLength, MinLength, Pattern, Required, ValidationResult, ValidationRule,
};
pub use widgets::{Badge, BadgeVariant, Chip, badge, chip};
pub use widgets::{
    BoundaryReset, CaughtPanic, ErrorBoundary, ErrorState, error_boundary, error_state,
    install_panic_capture,
};
pub use widgets::{Breadcrumb, breadcrumb};
pub use widgets::{Button, ButtonTextInfo, ButtonVariant, button};
pub use widgets::{Checkbox, checkbox};
pub use widgets::{ColorPicker, Hsl, Hsv, color_picker};
#[cfg(feature = "overlays")]
pub use widgets::{ContextMenu, MenuBar, MenuBarDirection, menu_bar, menu_bar_item};
pub use widgets::{
    DECELERATION_FAST, DECELERATION_NORMAL, DEFAULT_FRICTION, DEFAULT_SCROLL_SENSITIVITY,
    INPUT_GRACE_PERIOD, ListItem, ListView, MAX_MOMENTUM_VELOCITY, RUBBER_BAND_COEFFICIENT,
    ScrollAxis, ScrollController, ScrollState, ScrollbarConfig, ScrollbarState, Scroller,
    SelectionState, VELOCITY_THRESHOLD, VELOCITY_WINDOW, list_view, scrollbar_view,
};
pub use widgets::{Dialog, alert_dialog, confirm_dialog, input_dialog};
pub use widgets::{DragPreview, Draggable, DropZone, drag_preview, draggable, drop_zone};
pub use widgets::{EmbeddedIconSet, Icon, IconButton, IconSet, IconSource, icon, icon_button};
pub use widgets::{EmptyState, empty_state};
pub use widgets::{Image, image};
#[cfg(feature = "toast")]
pub use widgets::{MAX_VISIBLE_TOASTS, ToastHost, ToastId, ToastPosition};
#[cfg(feature = "overlays")]
pub use widgets::{
    Menu, MenuBarItem, MenuEntry, MenuItem, menu, menu_item, menu_section, menu_separator,
};
pub use widgets::{NumberInput, NumberInputState, number_input};
pub use widgets::{Panel, panel};
pub use widgets::{ProgressBar, Spinner, progress_bar, spinner};
pub use widgets::{RadioButton, RadioGroup, radio_button, radio_group};
pub use widgets::{RichLabel, rich_label};
pub use widgets::{
    ScrollViewBuilder, apply_scroll_offset, apply_scroll_offset_2d, apply_scroll_offset_2d_current,
    apply_scroll_offset_current, scroll_view,
};
#[cfg(feature = "overlays")]
pub use widgets::{Select, SelectOption, select, select_items, select_option};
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
pub use widgets::{TreeNode, TreeView, tree_view};

// Overlay system (tooltips, dropdowns, modals)
#[cfg(feature = "overlays")]
pub mod overlay;
#[cfg(feature = "overlays")]
pub use overlay::{
    Alignment, Backdrop, ContextMenuRegistration, Detent, DrawerEdge, Dropdown,
    DropdownRegistration, FloatingRegistration, Modal, ModalBackdrop, OverlayLayer,
    OverlayRegistration, OverlayResolver, Popover, PopoverRegistration, PopoverSurface, PresentExt,
    Presentation, PresentationRegistration, Presented, StandardResolver, Tooltip, TooltipContent,
    TooltipRegistration, UserDismissReason, popover_panel,
};
#[cfg(all(feature = "overlays", feature = "toast"))]
pub use overlay::{ToastLayerExt, ToastStackRegistration};

// Developer tools (visual inspector panel, performance profiler)
#[cfg(any(feature = "inspector", feature = "profiler"))]
pub mod tools;
#[cfg(feature = "profiler")]
pub use tools::ProfilerPanel;
#[cfg(feature = "inspector")]
pub use tools::{DockSide, ElementInfo, InspectorPanel, PropertyEdit};
#[cfg(all(feature = "profiler", feature = "testing"))]
pub use tools::{FrameDetail, ProfileSnapshot, TimelineBar};

// Extractable example scenes for headless smoke testing
#[cfg(feature = "example-scenes")]
pub mod example_scenes;

// ============================================================================
// Ambient Timer
// ============================================================================

use lumina::TimerHandle;
use std::cell::{Cell, OnceCell, RefCell};

thread_local! {
    static AMBIENT_TIMER: RefCell<Option<TimerHandle>> = const { RefCell::new(None) };
}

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
    AMBIENT_TIMER.with(|cell| {
        *cell.borrow_mut() = Some(handle);
    });
}

/// Returns the ambient [`TimerHandle`], if one has been set via [`set_timer()`].
pub fn current_timer() -> Option<TimerHandle> {
    AMBIENT_TIMER.with(|cell| cell.borrow().clone())
}

// ---------------------------------------------------------------------------
// Ambient Reduced-Motion Preference
// ---------------------------------------------------------------------------

thread_local! {
    /// `None` until first queried or explicitly set, then cached. Resolving the
    /// OS preference can be costly (macOS shells out to `defaults`), so it is
    /// done at most once per thread.
    static REDUCE_MOTION: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Overrides the ambient "reduce motion" accessibility preference.
///
/// Call once during app setup to force the value (e.g. from an in-app settings
/// toggle), or in tests to make motion-dependent behavior deterministic. When
/// left unset, [`reduce_motion`] resolves it from the OS the first time it is
/// read and caches the result.
///
/// [`NavigationStack`] maps every animated [`NavTransition`] to an instant swap
/// while this is `true`, honoring the user's accessibility choice without any
/// per-screen wiring.
pub fn set_reduce_motion(reduce: bool) {
    REDUCE_MOTION.with(|cell| cell.set(Some(reduce)));
}

/// Returns whether the user prefers reduced motion.
///
/// Resolved from [`lumina::MotionPreference`] the first time it is queried and
/// cached thereafter; override with [`set_reduce_motion`]. Defaults to `false`
/// on platforms with no signal.
pub fn reduce_motion() -> bool {
    REDUCE_MOTION.with(|cell| match cell.get() {
        Some(value) => value,
        None => {
            let value = lumina::MotionPreference::detect().prefers_reduced();
            cell.set(Some(value));
            value
        }
    })
}

// ---------------------------------------------------------------------------
// Ambient Text Hit-Test Cache
// ---------------------------------------------------------------------------

use lumina::TextHitCache;
use std::collections::HashMap;

thread_local! {
    static TEXT_HIT_CACHE: RefCell<Option<HashMap<String, TextHitCache>>> = const { RefCell::new(None) };
}

/// Sets the ambient text hit-test cache (called by the app after each render frame).
///
/// The cache maps view keys to grapheme boundary positions, enabling
/// click-to-position in text input widgets.
pub fn set_text_hit_cache(cache: HashMap<String, TextHitCache>) {
    TEXT_HIT_CACHE.with(|cell| {
        *cell.borrow_mut() = Some(cache);
    });
}

/// Maps window coordinates to a byte offset in the text identified by `key`.
///
/// Returns `None` if no cache exists for the key or the coordinates
/// don't resolve to a valid position.
pub fn text_hit_test(key: &str, window_x: f32, window_y: f32) -> Option<usize> {
    TEXT_HIT_CACHE.with(|cell| {
        cell.borrow()
            .as_ref()
            .and_then(|caches| caches.get(key))
            .and_then(|cache| cache.hit_test(window_x, window_y))
    })
}

// ---------------------------------------------------------------------------
// Safe-area insets (thread-local ambient)
// ---------------------------------------------------------------------------

thread_local! {
    static SAFE_AREA_INSETS: std::cell::Cell<lumina::api::SafeAreaInsets> =
        const { std::cell::Cell::new(lumina::api::SafeAreaInsets::ZERO) };
}

/// Sets the ambient safe-area insets (called by the app runner each frame).
pub fn set_safe_area_insets(insets: lumina::api::SafeAreaInsets) {
    SAFE_AREA_INSETS.with(|cell| cell.set(insets));
}

/// Window regions obscured by platform UI, in logical pixels.
///
/// The dominant producer is the on-screen keyboard on mobile web (and later
/// native mobile targets); desktop reads all-zero. Build closures can use
/// this to pad layouts or scroll focused content clear of the keyboard —
/// the value updates when the keyboard appears, disappears, or the device
/// rotates.
pub fn safe_area_insets() -> lumina::api::SafeAreaInsets {
    SAFE_AREA_INSETS.with(|cell| cell.get())
}

// ---------------------------------------------------------------------------
// Ambient Viewport Signal
// ---------------------------------------------------------------------------

thread_local! {
    static AMBIENT_VIEWPORT: OnceCell<Signal<Viewport>> = const { OnceCell::new() };
}

/// Returns the ambient viewport signal.
///
/// Reading it inside a build closure creates a reactive dependency: the
/// build re-runs when the window resizes. Outside an app runner (golden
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
    AMBIENT_VIEWPORT.with(|cell| cell.get_or_init(|| Signal::new(Viewport::FALLBACK)).clone())
}

// ---------------------------------------------------------------------------
// Scroll-container registry (thread-local ambient)
// ---------------------------------------------------------------------------

use lumina::Signal;

thread_local! {
    static SCROLL_CONTAINERS: RefCell<HashMap<String, Signal<ScrollState>>> =
        RefCell::new(HashMap::new());
}

/// Registers a scroll container's state signal under its viewport key.
///
/// `scroll_view` (and the app runner's root scroll) call this during build so
/// the runner can route programmatic scroll adjustments — revealing the
/// focused widget when the on-screen keyboard appears, or when focus moves to
/// an offscreen field — through the same signal user gestures drive. The
/// signal stays the single authority over scroll position.
///
/// Custom scrollable widgets should register too if they want reveal
/// behavior; the key must match the view that carries `Overflow::Scroll`.
/// Re-registering a key replaces the entry. Entries for containers that no
/// longer exist are inert — lookups only come from live-tree ancestor
/// queries.
pub fn register_scroll_container(viewport_key: impl Into<String>, signal: &Signal<ScrollState>) {
    let key = viewport_key.into();
    SCROLL_CONTAINERS.with(|cell| {
        cell.borrow_mut().insert(key, signal.clone());
    });
}

/// Looks up a registered scroll container's state signal by viewport key.
pub fn scroll_container_signal(viewport_key: &str) -> Option<Signal<ScrollState>> {
    SCROLL_CONTAINERS.with(|cell| cell.borrow().get(viewport_key).cloned())
}

thread_local! {
    /// Viewport keys whose laid-out height is pushed into a signal after each
    /// layout pass — the backing of a fill-to-container virtualized list, which
    /// needs its measured height to decide which rows to render.
    static MEASURED_VIEWPORTS: RefCell<HashMap<String, Signal<f32>>> =
        RefCell::new(HashMap::new());
}

/// Registers `signal` to receive the laid-out height of the view keyed
/// `viewport_key`, refreshed by [`apply_measured_viewports`] after every layout.
///
/// A widget that fills its container can't know its own height at build time —
/// layout resolves it one step later. It keys its viewport, registers a height
/// signal here, and reads that signal back to size itself; the value settles on
/// the next frame. Look the signal up with [`measured_viewport_signal`] before
/// creating a new one so the measured height survives rebuilds (a fresh signal
/// each build would oscillate between the seed and the measurement).
pub fn register_measured_viewport(viewport_key: impl Into<String>, signal: &Signal<f32>) {
    MEASURED_VIEWPORTS.with(|cell| {
        cell.borrow_mut()
            .insert(viewport_key.into(), signal.clone());
    });
}

/// Looks up the height signal registered for `viewport_key` — the persistence
/// handle a fill-mode widget reuses across rebuilds rather than re-seeding.
pub fn measured_viewport_signal(viewport_key: &str) -> Option<Signal<f32>> {
    MEASURED_VIEWPORTS.with(|cell| cell.borrow().get(viewport_key).cloned())
}

/// Pushes each registered viewport's laid-out height into its signal. The app
/// runner calls this once per frame, after layout. Keys absent from the tree
/// are skipped, so a stale registration is inert. Entries are cloned out before
/// updating: a `set` runs dependent effects synchronously, which may rebuild
/// and re-register — that must not run while the registry is borrowed.
pub fn apply_measured_viewports(tree: &lumina::ViewTree) {
    let entries: Vec<(String, Signal<f32>)> = MEASURED_VIEWPORTS.with(|cell| {
        cell.borrow()
            .iter()
            .map(|(key, signal)| (key.clone(), signal.clone()))
            .collect()
    });
    for (key, signal) in entries {
        if let Some((_, rect)) = tree.view_by_key(&key)
            && (signal.get_untracked() - rect.height).abs() > 0.5
        {
            signal.set(rect.height);
        }
    }
}

// ---------------------------------------------------------------------------
// Build Phase Profiling (thread-local accumulator)
// ---------------------------------------------------------------------------

#[cfg(feature = "profiler")]
thread_local! {
    static BUILD_PHASES: RefCell<Vec<(&'static str, std::time::Duration)>> = const { RefCell::new(Vec::new()) };
}

/// Records a named phase duration from inside a build closure.
///
/// Build closures run inside an `Effect` and don't have access to the
/// renderer's profiler. This pushes the measurement into a thread-local
/// accumulator that the app runner drains after `apply_pending_view()` and
/// feeds into the profiler's span collector.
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
#[cfg(feature = "profiler")]
pub fn record_build_phase(label: &'static str, duration: std::time::Duration) {
    BUILD_PHASES.with(|phases| {
        phases.borrow_mut().push((label, duration));
    });
}

/// Drains all recorded build phases.
///
/// Called by the app runner after `apply_pending_view()`. Returns the
/// accumulated phases so they can be fed to
/// `profiler.record_phase(label, duration)`.
#[cfg(feature = "profiler")]
pub fn drain_build_phases() -> Vec<(&'static str, std::time::Duration)> {
    BUILD_PHASES.with(|phases| phases.borrow_mut().drain(..).collect())
}

// ---------------------------------------------------------------------------
// Post-build animation sync callbacks
// ---------------------------------------------------------------------------

type AnimSyncFn = Box<dyn Fn(&mut lumina::InteractionContext)>;

thread_local! {
    static POST_BUILD_CALLBACKS: RefCell<Vec<AnimSyncFn>> = const { RefCell::new(Vec::new()) };
}

/// Registers a callback to run after each UI rebuild.
///
/// Widgets call this during `build()` to sync animation state (e.g., toggle
/// knob position) without leaking internal keys into user code.
pub fn register_post_build(f: impl Fn(&mut lumina::InteractionContext) + 'static) {
    POST_BUILD_CALLBACKS.with(|cbs| {
        cbs.borrow_mut().push(Box::new(f));
    });
}

/// Resets all per-build ID counters (overlay keys, menu IDs).
///
/// Called by the app runner at the start of each rebuild so that
/// widget keys are deterministic and stable across rebuilds.
pub fn reset_build_ids() {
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
    POST_BUILD_CALLBACKS.with(|cbs| {
        let callbacks: Vec<_> = cbs.borrow_mut().drain(..).collect();
        for cb in &callbacks {
            cb(ctx);
        }
    });
}

/// Library version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod prelude {
    //! Convenient imports for common usage.
    //!
    //! ```ignore
    //! use lumina_ui::prelude::*;
    //! ```

    pub use crate::{
        // Animation
        Animated,
        AnimationGroup,
        Badge,
        BadgeVariant,
        Breadcrumb,
        Button,
        ButtonVariant,
        Checkbox,
        Chip,
        ColorPicker,
        Dialog,
        Divider,
        DragPreview,
        Draggable,
        DropZone,
        Email,
        EmbeddedIconSet,
        // Navigation runtime
        EntryScope,
        FormLayout,
        FrostedTheme,
        GlassTheme,
        GroupMode,
        HStack,
        HighContrastTheme,
        Hsl,
        Hsv,
        Icon,
        IconButton,
        IconSet,
        IconSource,
        Image,
        Interpolate,
        LabelView,
        ListDetail,
        ListItem,
        ListView,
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
        Pattern,
        PopAttempt,
        PopSource,
        ProgressBar,
        RadioButton,
        RadioGroup,
        Required,
        RichLabel,
        ScrollAxis,
        ScrollController,
        ScrollState,
        ScrollViewBuilder,
        ScrollbarConfig,
        ScrollbarState,
        SelectionState,
        SharedTransition,
        ShortcutLabel,
        ShortcutOverlay,
        Slider,
        SortDirection,
        Spacer,
        Spinner,
        SplitDirection,
        SplitView,
        Spring,
        Spring2D,
        StatusBar,
        Table,
        TableColumn,
        Tabs,
        TextArea,
        TextFieldState,
        TextInput,
        ThemeContext,
        Toast,
        ToastVariant,
        Toggle,
        TreeNode,
        TreeView,
        Tween,
        VStack,
        ValidationResult,
        ValidationRule,
        Viewport,
        WidgetIcons,
        ZStack,
        // Responsive
        adaptive,
        alert_dialog,
        badge,
        breadcrumb,
        // View-based widgets
        button,
        checkbox,
        chip,
        color_picker,
        // Component primitive
        component,
        confirm_dialog,
        divider,
        drag_preview,
        draggable,
        drop_zone,
        form,
        // Theming
        frosted_palette,
        glass_palette,
        high_contrast_palette,
        hstack,
        icon,
        icon_button,
        image,
        input_dialog,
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
        // Shared-element (hero) transitions
        shared_transition,
        shortcut_label,
        shortcut_overlay,
        slider,
        spacer,
        spinner,
        split_view,
        status_bar,
        table,
        tabs,
        text_area,
        text_input,
        toast,
        toggle,
        toggle_knob_key,
        transition_group,
        tree_view,
        viewport,
        // Layout helpers
        vstack,
        width_class,
        zstack,
    };

    // Responsive size classes
    pub use crate::{Adaptive, Breakpoints, SizeClass, set_breakpoints};

    // Overlay system
    #[cfg(feature = "overlays")]
    pub use crate::{
        Alignment, Backdrop, ContextMenu, ContextMenuRegistration, ContextMenuTheme, Detent,
        DrawerEdge, Dropdown, DropdownRegistration, FloatingRegistration, Menu, MenuBar,
        MenuBarDirection, MenuBarItem, MenuEntry, MenuItem, Modal, ModalBackdrop, OverlayLayer,
        OverlayRegistration, OverlayResolver, PresentExt, Presentation, PresentationRegistration,
        Presented, Select, SelectOption, SidebarLayout, StandardResolver, Toolbar, ToolbarItem,
        Tooltip, TooltipContent, TooltipRegistration, UserDismissReason, menu, menu_bar,
        menu_bar_item, menu_item, menu_section, menu_separator, select, select_items,
        select_option, sidebar_layout, toolbar,
    };

    // Toast host (system around the toast card)
    #[cfg(all(feature = "overlays", feature = "toast"))]
    pub use crate::ToastLayerExt;
    #[cfg(feature = "toast")]
    pub use crate::{MAX_VISIBLE_TOASTS, ToastHost, ToastId, ToastPosition};

    // Ambient timer
    pub use crate::{current_timer, set_timer};

    // Ambient reduced-motion preference
    pub use crate::{reduce_motion, set_reduce_motion};

    // Re-export commonly used lumina types
    pub use lumina::{
        BlendSpace, // Compositing color space (see AppBuilder::blend_space)
        Color,
        Computed,
        CursorStyle,
        DragData,
        DragState,
        Effect,
        EventResult,
        Filter, // Box-shadow stacks & layer filters (ButtonSurface)
        Key,
        KeyEvent,
        Modifier,
        PointerEvent,
        Quad,
        Shadow,
        Shortcut,
        ShortcutRegistry, // Keyboard shortcuts
        Signal,
        Style,
        StyleOverride, // Drag-and-drop
        TimerHandle,
        Transition, // Animation timing presets
        View,
        ViewTree,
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
mod scroll_registry_tests {
    use super::*;

    #[test]
    fn register_and_lookup() {
        let signal = Signal::new(ScrollState::new());
        register_scroll_container("test-viewport", &signal);

        let found = scroll_container_signal("test-viewport").expect("registered");
        // Writes through the looked-up signal reach the original.
        let mut state = found.get();
        state.set_bounds(0.0, 0.0, 1000.0, 400.0);
        state.scroll_to(150.0, false);
        found.set(state);
        assert_eq!(signal.get().offset(), 150.0);

        assert!(scroll_container_signal("unknown-viewport").is_none());
    }

    #[test]
    fn re_registering_replaces_the_entry() {
        let first = Signal::new(ScrollState::new());
        let second = Signal::new(ScrollState::new());
        register_scroll_container("swap-viewport", &first);
        register_scroll_container("swap-viewport", &second);

        let found = scroll_container_signal("swap-viewport").expect("registered");
        let mut state = found.get();
        state.set_bounds(0.0, 0.0, 500.0, 100.0);
        state.scroll_to(42.0, false);
        found.set(state);
        assert_eq!(second.get().offset(), 42.0);
        assert_eq!(first.get().offset(), 0.0);
    }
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
