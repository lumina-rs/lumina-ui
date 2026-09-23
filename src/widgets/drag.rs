//! Drag-and-drop convenience widgets.
//!
//! This module provides builder widgets that wrap Lumina's low-level drag-and-drop
//! API with theme integration and ergonomic defaults.
//!
//! # Architecture
//!
//! Lumina provides the engine-level drag primitives (`View::draggable()`,
//! `View::drop_target()`, `DragData`, etc.). This module adds:
//!
//! - **[`Draggable`]**: Builder that wraps a view as a drag source with theme-driven
//!   hover/pressed/dragging visuals and cursor management.
//! - **[`DropZone`]**: Builder that wraps a view as a drop target with automatic
//!   highlight styling when a valid drag hovers over it.
//! - **[`DragPreview`]**: Absolutely-positioned floating view that tracks cursor
//!   position during a drag, suitable for ghost image previews.
//!
//! # Example
//!
//! ```ignore
//! use lumina::{DragData, Signal};
//! use lumina::api::drag::accepts;
//! use lumina_ui::widgets::drag::*;
//!
//! // Drag source
//! let card_view = View::new().text("Drag me");
//! let source = draggable(card_view, DragData::new(42u32)).build();
//!
//! // Drop target
//! let slot_view = View::new().text("Drop here");
//! let target = drop_zone(slot_view)
//!     .accepts::<u32>()
//!     .on_drop(|data, x, y| {
//!         println!("Dropped: {:?}", data.get::<u32>());
//!         EventResult::Consume
//!     })
//!     .build();
//!
//! // Floating preview (tracks cursor during drag)
//! let pos = Signal::new(None);
//! let preview = drag_preview(&pos)
//!     .content(View::new().text("Ghost"))
//!     .build();
//! ```

use lumina::api::drag::accepts as accepts_type;
use lumina::{
    Color, DragData, EventResult, Radius, Signal, Style, StyleOverride, Transition, View,
};

use crate::theme::{Theme, ThemeContext};

// =============================================================================
// Theme color snapshot
// =============================================================================

/// Snapshot of drag-related theme colors, captured at build time.
#[derive(Debug, Clone)]
#[allow(dead_code)] // error/invalid_indicator_color reserved for invalid-drop visuals
pub(crate) struct DragThemeColors {
    pub primary: Color,
    pub error: Color,
    pub preview_opacity: f32,
    pub drop_highlight_color: Color,
    pub drop_highlight_border_width: f32,
    pub drop_highlight_background_alpha: f32,
    pub drop_highlight_glow: f32,
    pub invalid_indicator_color: Color,
    pub source_drag_scale: f32,
    pub source_drag_opacity: f32,
    pub corner_radius: f32,
}

impl DragThemeColors {
    pub fn from_theme(theme: &dyn Theme) -> Self {
        theme.drag().debug_validate();
        let colors = theme.colors();
        let drag = theme.drag();
        let radii = theme.radii();
        Self {
            primary: colors.primary,
            error: colors.error,
            preview_opacity: drag.preview_opacity,
            drop_highlight_color: drag.drop_highlight_color.unwrap_or(colors.primary),
            drop_highlight_border_width: drag.drop_highlight_border_width,
            drop_highlight_background_alpha: drag.drop_highlight_background_alpha,
            drop_highlight_glow: drag.drop_highlight_glow,
            invalid_indicator_color: drag.invalid_indicator_color.unwrap_or(colors.error),
            source_drag_scale: drag.source_drag_scale,
            source_drag_opacity: drag.source_drag_opacity,
            corner_radius: radii.md,
        }
    }
}

// =============================================================================
// Draggable
// =============================================================================

/// Builder for a drag source widget.
///
/// Wraps a content view with Lumina's `draggable()` API and applies
/// theme-driven visual feedback (cursor, hover lift, pressed shrink).
///
/// # Example
///
/// ```ignore
/// let view = draggable(my_card, DragData::new(card_id)).build();
/// ```
///
/// To show a preview during drag, use [`AppBuilder::on_frame`] with
/// [`ViewTree::drag_position()`] to update a signal, then pass it to
/// [`drag_preview()`].
pub struct Draggable {
    content: View,
    data: DragData,
    threshold: Option<f32>,
    on_start: Option<Box<dyn Fn(&DragData) -> EventResult>>,
    colors: Option<DragThemeColors>,
}

/// Creates a [`Draggable`] builder that wraps `content` as a drag source.
///
/// The `data` payload is attached to the drag operation and delivered to
/// drop targets via their `on_drop` callback.
pub fn draggable(content: View, data: DragData) -> Draggable {
    Draggable {
        content,
        data,
        threshold: None,
        on_start: None,
        colors: None,
    }
}

impl Draggable {
    /// Sets the minimum pointer movement before the drag activates.
    ///
    /// Default is 5 logical pixels (Lumina's `DEFAULT_DRAG_THRESHOLD`).
    pub fn threshold(mut self, px: f32) -> Self {
        self.threshold = Some(px);
        self
    }

    /// Callback fired when the drag starts (after crossing the threshold).
    ///
    /// Return `EventResult::Consume` to let the drag start, or
    /// `EventResult::Propagate` to decline it: nothing is dragged and the
    /// press carries on as an ordinary press, so it still clicks on release.
    pub fn on_start(mut self, f: impl Fn(&DragData) -> EventResult + 'static) -> Self {
        self.on_start = Some(Box::new(f));
        self
    }

    /// Applies theme styling from the given theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(DragThemeColors::from_theme(theme));
        self
    }

    /// Applies dark theme styling.
    pub fn dark(mut self) -> Self {
        let dark = ThemeContext::current_dark();
        self.colors = Some(DragThemeColors::from_theme(dark.as_ref()));
        self
    }

    /// Builds the final [`View`] with drag source behavior.
    ///
    /// The content view's existing style is preserved. The builder adds
    /// drag behavior, hover/pressed overlays, and transition animation
    /// on top of whatever styling the content already has.
    pub fn build(self) -> View {
        let tc = self
            .colors
            .unwrap_or_else(|| DragThemeColors::from_theme(&*ThemeContext::current_theme()));

        // Don't call .style() — that would replace the content's existing style.
        // Only add behavioral wiring and interactive style overlays.
        let mut view = self
            .content
            .draggable(self.data)
            .hover_style(
                StyleOverride::new()
                    .shadow(8.0, tc.primary.with_alpha(0.15), [0.0, 4.0])
                    .translation(0.0, -1.0),
            )
            .pressed_style(
                StyleOverride::new()
                    .scale(tc.source_drag_scale)
                    .opacity(tc.source_drag_opacity),
            )
            .transition(Transition::SNAPPY);

        if let Some(px) = self.threshold {
            view = view.drag_threshold(px);
        }

        if let Some(on_start) = self.on_start {
            view = view.on_drag_start(on_start);
        }

        view
    }
}

impl From<Draggable> for View {
    fn from(d: Draggable) -> View {
        d.build()
    }
}

// =============================================================================
// DropZone
// =============================================================================

/// Builder for a drop target widget.
///
/// Wraps a content view with Lumina's `drop_target()` API and applies
/// theme-driven highlight styling when a valid drag hovers over it.
///
/// # Example
///
/// ```ignore
/// let slot = drop_zone(slot_view)
///     .accepts::<MyPayload>()
///     .on_drop(|data, x, y| {
///         let payload = data.get::<MyPayload>().unwrap();
///         EventResult::Consume
///     })
///     .build();
/// ```
pub struct DropZone {
    content: View,
    accepts_fn: Option<Box<dyn Fn(&DragData) -> bool>>,
    on_drop_fn: Option<Box<dyn Fn(DragData, f32, f32) -> EventResult>>,
    on_enter_fn: Option<Box<dyn Fn(&DragData) -> EventResult>>,
    on_leave_fn: Option<Box<dyn Fn() -> EventResult>>,
    highlight_style: Option<StyleOverride>,
    colors: Option<DragThemeColors>,
}

/// Creates a [`DropZone`] builder that wraps `content` as a drop target.
///
/// You must call `.accepts::<T>()` or `.accepts_fn()` to specify which
/// drag payloads this zone accepts.
pub fn drop_zone(content: View) -> DropZone {
    DropZone {
        content,
        accepts_fn: None,
        on_drop_fn: None,
        on_enter_fn: None,
        on_leave_fn: None,
        highlight_style: None,
        colors: None,
    }
}

impl DropZone {
    /// Accepts drag payloads of type `T`.
    ///
    /// This is a convenience for `.accepts_fn(accepts::<T>())`.
    pub fn accepts<T: 'static>(mut self) -> Self {
        self.accepts_fn = Some(Box::new(accepts_type::<T>()));
        self
    }

    /// Accepts drag payloads matching a custom predicate.
    pub fn accepts_fn(mut self, f: impl Fn(&DragData) -> bool + 'static) -> Self {
        self.accepts_fn = Some(Box::new(f));
        self
    }

    /// Callback fired when a payload is dropped on this zone.
    ///
    /// Receives the [`DragData`] and the drop coordinates (x, y).
    pub fn on_drop(mut self, f: impl Fn(DragData, f32, f32) -> EventResult + 'static) -> Self {
        self.on_drop_fn = Some(Box::new(f));
        self
    }

    /// Callback fired when a drag enters this zone's bounds.
    pub fn on_enter(mut self, f: impl Fn(&DragData) -> EventResult + 'static) -> Self {
        self.on_enter_fn = Some(Box::new(f));
        self
    }

    /// Callback fired when a drag leaves this zone's bounds.
    pub fn on_leave(mut self, f: impl Fn() -> EventResult + 'static) -> Self {
        self.on_leave_fn = Some(Box::new(f));
        self
    }

    /// Custom style override applied when a valid drag hovers over this zone.
    ///
    /// If not set, a theme-derived highlight style is used (colored border +
    /// tinted background + glow).
    pub fn highlight_style(mut self, style: StyleOverride) -> Self {
        self.highlight_style = Some(style);
        self
    }

    /// Applies theme styling from the given theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(DragThemeColors::from_theme(theme));
        self
    }

    /// Applies dark theme styling.
    pub fn dark(mut self) -> Self {
        let dark = ThemeContext::current_dark();
        self.colors = Some(DragThemeColors::from_theme(dark.as_ref()));
        self
    }

    /// Builds the final [`View`] with drop target behavior.
    pub fn build(self) -> View {
        let tc = self
            .colors
            .unwrap_or_else(|| DragThemeColors::from_theme(&*ThemeContext::current_theme()));

        let accepts = self.accepts_fn.unwrap_or_else(|| {
            // Accept everything if no predicate specified
            Box::new(|_: &DragData| true)
        });

        let highlight = self.highlight_style.unwrap_or_else(|| {
            let color = tc.drop_highlight_color;
            StyleOverride::new()
                .border(tc.drop_highlight_border_width, color)
                .background(color.with_alpha(tc.drop_highlight_background_alpha))
                .shadow(tc.drop_highlight_glow, color.with_alpha(0.25), [0.0, 0.0])
        });

        let mut view = self
            .content
            .drop_target(accepts)
            .drag_over_style(highlight)
            .transition(Transition::SNAPPY);

        if let Some(on_drop) = self.on_drop_fn {
            view = view.on_drop(on_drop);
        }

        if let Some(on_enter) = self.on_enter_fn {
            view = view.on_drag_enter(on_enter);
        }

        if let Some(on_leave) = self.on_leave_fn {
            view = view.on_drag_leave(on_leave);
        }

        view
    }
}

impl From<DropZone> for View {
    fn from(d: DropZone) -> View {
        d.build()
    }
}

// =============================================================================
// DragPreview
// =============================================================================

/// Builder for a floating drag preview widget.
///
/// Creates an absolutely-positioned view that tracks cursor position during
/// a drag operation. Use [`AppBuilder::on_frame`] with
/// [`ViewTree::drag_position()`] to update the signal each frame.
///
/// The preview should be placed at the root of your view tree so it
/// renders above all other content.
///
/// # Example
///
/// ```ignore
/// let drag_pos = Signal::new(None);
///
/// app("Demo")
///     .on_frame({
///         let drag_pos = drag_pos.clone();
///         move |tree| drag_pos.set(tree.drag_position())
///     })
///     .build(move |_cx| {
///         let preview = drag_preview(&drag_pos)
///             .content(View::new().text("Dragging..."))
///             .build();
///         // ... include preview in your view tree
///     })
///     .run();
/// ```
pub struct DragPreview {
    position: Signal<Option<[f32; 2]>>,
    content: Option<View>,
    offset: [f32; 2],
    colors: Option<DragThemeColors>,
}

/// Creates a [`DragPreview`] builder bound to a position signal.
///
/// The signal should contain `Some([x, y])` during an active drag and
/// `None` otherwise. Use [`AppBuilder::on_frame`] with
/// [`ViewTree::drag_position()`] to update it.
pub fn drag_preview(position: &Signal<Option<[f32; 2]>>) -> DragPreview {
    DragPreview {
        position: position.clone(),
        content: None,
        offset: [12.0, 12.0],
        colors: None,
    }
}

impl DragPreview {
    /// Sets the preview content view.
    ///
    /// This view will be rendered at the cursor position during drag.
    pub fn content(mut self, view: View) -> Self {
        self.content = Some(view);
        self
    }

    /// Offset from the cursor position (default: `[12, 12]`).
    pub fn offset(mut self, x: f32, y: f32) -> Self {
        self.offset = [x, y];
        self
    }

    /// Applies theme styling from the given theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(DragThemeColors::from_theme(theme));
        self
    }

    /// Applies dark theme styling.
    pub fn dark(mut self) -> Self {
        let dark = ThemeContext::current_dark();
        self.colors = Some(DragThemeColors::from_theme(dark.as_ref()));
        self
    }

    /// Returns the theme's recommended preview opacity.
    ///
    /// Use this when building custom preview content to make it
    /// semi-transparent during drag:
    ///
    /// ```ignore
    /// let opacity = preview_builder.opacity();
    /// let preview = drag_preview(&pos)
    ///     .content(View::new()
    ///         .style(Style::new().background(color.with_alpha(opacity))))
    ///     .build();
    /// ```
    pub fn opacity(&self) -> f32 {
        self.colors.as_ref().map_or(0.75, |c| c.preview_opacity)
    }

    /// Builds the final [`View`].
    ///
    /// When the position signal is `None`, the preview is hidden (zero-size,
    /// off-screen). When `Some([x, y])`, it positions itself absolutely at
    /// those coordinates with the configured offset.
    pub fn build(self) -> View {
        let tc = self
            .colors
            .unwrap_or_else(|| DragThemeColors::from_theme(&*ThemeContext::current_theme()));
        let pos = self.position.get();
        let content = self.content.unwrap_or_else(|| View::new().text(""));

        match pos {
            Some([x, y]) => {
                let left = x + self.offset[0];
                let top = y + self.offset[1];

                View::new()
                    .style(
                        Style::new()
                            .absolute()
                            .left(left)
                            .top(top)
                            .z_index(1000.0)
                            .corner_radius(Radius::Px(tc.corner_radius))
                            .opacity(tc.preview_opacity)
                            .pointer_events_none(),
                    )
                    .child(content)
            }
            None => {
                // Hidden: zero-size, off-screen
                View::new().style(
                    Style::new()
                        .absolute()
                        .width(0.0)
                        .height(0.0)
                        .pointer_events_none(),
                )
            }
        }
    }
}

impl From<DragPreview> for View {
    fn from(d: DragPreview) -> View {
        d.build()
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DefaultTheme, DragTheme, FrostedTheme, ObsidianTheme};

    // -------------------------------------------------------------------------
    // DragThemeColors
    // -------------------------------------------------------------------------

    #[test]
    fn drag_theme_colors_from_default() {
        let theme = DefaultTheme::new();
        let tc = DragThemeColors::from_theme(&theme);
        assert_eq!(tc.preview_opacity, 0.75);
        assert_eq!(tc.drop_highlight_border_width, 2.0);
        assert!(tc.source_drag_scale > 0.0 && tc.source_drag_scale <= 1.0);
    }

    #[test]
    fn drag_theme_colors_light_vs_dark() {
        let frosted = FrostedTheme::new();
        let obsidian = ObsidianTheme::new();
        let light = DragThemeColors::from_theme(&frosted);
        let dark = DragThemeColors::from_theme(&obsidian);

        // Primary colors should differ between light and dark themes
        assert_ne!(light.primary.r, dark.primary.r);
    }

    #[test]
    fn drag_theme_falls_back_to_primary() {
        let theme = DefaultTheme::new();
        let tc = DragThemeColors::from_theme(&theme);
        // drop_highlight_color should be the primary color (fallback)
        assert_eq!(tc.drop_highlight_color.r, tc.primary.r);
        assert_eq!(tc.drop_highlight_color.g, tc.primary.g);
    }

    #[test]
    fn drag_theme_falls_back_to_error() {
        let theme = DefaultTheme::new();
        let tc = DragThemeColors::from_theme(&theme);
        assert_eq!(tc.invalid_indicator_color.r, tc.error.r);
    }

    // -------------------------------------------------------------------------
    // Draggable
    // -------------------------------------------------------------------------

    #[test]
    fn draggable_creates_view() {
        let content = View::new().text("Drag me");
        let view = draggable(content, DragData::new(42u32)).build();
        let _ = view.id();
    }

    #[test]
    fn draggable_with_threshold() {
        let content = View::new().text("Card");
        let view = draggable(content, DragData::new("payload"))
            .threshold(10.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn draggable_with_on_start() {
        let content = View::new().text("Card");
        let view = draggable(content, DragData::new(1u32))
            .on_start(|_| EventResult::Consume)
            .build();
        let _ = view.id();
    }

    #[test]
    fn draggable_with_theme() {
        let content = View::new().text("Card");
        let theme = FrostedTheme::new();
        let view = draggable(content, DragData::new(1u32))
            .theme(&theme)
            .build();
        let _ = view.id();
    }

    #[test]
    fn draggable_converts_to_view() {
        let content = View::new().text("Card");
        let _view: View = draggable(content, DragData::new(1u32)).into();
    }

    // -------------------------------------------------------------------------
    // DropZone
    // -------------------------------------------------------------------------

    #[test]
    fn drop_zone_creates_view() {
        let content = View::new().text("Drop here");
        let view = drop_zone(content).accepts::<u32>().build();
        let _ = view.id();
    }

    #[test]
    fn drop_zone_with_callbacks() {
        let content = View::new().text("Slot");
        let view = drop_zone(content)
            .accepts::<String>()
            .on_drop(|_data, _x, _y| EventResult::Consume)
            .on_enter(|_data| EventResult::Consume)
            .on_leave(|| EventResult::Consume)
            .build();
        let _ = view.id();
    }

    #[test]
    fn drop_zone_with_custom_highlight() {
        let content = View::new().text("Slot");
        let view = drop_zone(content)
            .accepts::<u32>()
            .highlight_style(
                StyleOverride::new()
                    .border(3.0, Color::hex(0xFF0000))
                    .background(Color::hex(0xFF0000).with_alpha(0.1)),
            )
            .build();
        let _ = view.id();
    }

    #[test]
    fn drop_zone_accepts_everything_by_default() {
        let content = View::new().text("Slot");
        let view = drop_zone(content).build();
        let _ = view.id();
    }

    #[test]
    fn drop_zone_with_accepts_fn() {
        let content = View::new().text("Slot");
        let view = drop_zone(content)
            .accepts_fn(|data| data.type_name().contains("u32"))
            .build();
        let _ = view.id();
    }

    #[test]
    fn drop_zone_with_theme() {
        let content = View::new().text("Slot");
        let theme = ObsidianTheme::new();
        let view = drop_zone(content).accepts::<u32>().theme(&theme).build();
        let _ = view.id();
    }

    #[test]
    fn drop_zone_converts_to_view() {
        let content = View::new().text("Slot");
        let _view: View = drop_zone(content).accepts::<u32>().into();
    }

    // -------------------------------------------------------------------------
    // DragPreview
    // -------------------------------------------------------------------------

    #[test]
    fn drag_preview_hidden_when_none() {
        let sig = Signal::new(None);
        let view = drag_preview(&sig)
            .content(View::new().text("Ghost"))
            .build();
        let _ = view.id();
    }

    #[test]
    fn drag_preview_visible_when_some() {
        let sig = Signal::new(Some([100.0, 200.0]));
        let view = drag_preview(&sig)
            .content(View::new().text("Ghost"))
            .build();
        let _ = view.id();
    }

    #[test]
    fn drag_preview_with_offset() {
        let sig = Signal::new(Some([50.0, 50.0]));
        let view = drag_preview(&sig)
            .content(View::new().text("Preview"))
            .offset(20.0, 20.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn drag_preview_with_theme() {
        let sig = Signal::new(Some([0.0, 0.0]));
        let theme = FrostedTheme::new();
        let view = drag_preview(&sig)
            .content(View::new().text("Preview"))
            .theme(&theme)
            .build();
        let _ = view.id();
    }

    #[test]
    fn drag_preview_converts_to_view() {
        let sig = Signal::new(None);
        let _view: View = drag_preview(&sig).content(View::new().text("Ghost")).into();
    }

    #[test]
    fn drag_preview_without_content() {
        let sig = Signal::new(Some([10.0, 10.0]));
        // Should not panic even without .content()
        let view = drag_preview(&sig).build();
        let _ = view.id();
    }

    // -------------------------------------------------------------------------
    // Theme integration
    // -------------------------------------------------------------------------

    #[test]
    fn all_themes_provide_drag_config() {
        let default = DefaultTheme::new();
        let frosted = FrostedTheme::new();
        let obsidian = ObsidianTheme::new();

        // All should return valid DragTheme (via default impl)
        let d1 = default.drag();
        let d2 = frosted.drag();
        let d3 = obsidian.drag();

        assert!(d1.preview_opacity > 0.0);
        assert!(d2.preview_opacity > 0.0);
        assert!(d3.preview_opacity > 0.0);
    }

    #[test]
    fn drag_theme_default_values() {
        let dt = DragTheme::default();
        assert_eq!(dt.preview_opacity, 0.75);
        assert_eq!(dt.drop_highlight_border_width, 2.0);
        assert_eq!(dt.drop_highlight_background_alpha, 0.12);
        assert_eq!(dt.drop_highlight_glow, 8.0);
        assert_eq!(dt.source_drag_scale, 0.97);
        assert_eq!(dt.source_drag_opacity, 0.6);
        assert!(dt.drop_highlight_color.is_none());
        assert!(dt.invalid_indicator_color.is_none());
    }
}
