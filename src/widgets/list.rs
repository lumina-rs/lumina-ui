//! Virtualized list widget for efficient rendering of large datasets.

use crate::{
    widget::{Widget, WidgetState, WidgetResponse, WidgetRenderOutput},
    input::InputState,
    theme::Theme,
};
use lumina::{Color, QuadInstance};

#[cfg(feature = "a11y")]
use lumina::{AccessibilityAttrs, Role};

/// Convert Color to [f32; 4] array for QuadInstance.
fn color_to_array(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

/// Create a basic QuadInstance with sensible defaults.
fn quad(position: [f32; 2], size: [f32; 2], color: [f32; 4]) -> QuadInstance {
    QuadInstance {
        position,
        size,
        color,
        radii: [0.0; 4],
        border_width: 0.0,
        border_color: [0.0; 4],
        shadow_softness: 0.0,
        shadow_color: [0.0; 4],
        shadow_offset: [0.0; 2],
        transform_style: [0.0; 4],
        texture_params: [0.0; 4],
        gradient_start: [0.0; 4],
        gradient_end: [0.0; 4],
        gradient_params: [0.0; 4],
    }
}

/// Style configuration for list items.
#[derive(Debug, Clone)]
pub struct ListStyle {
    /// Height of each item.
    pub item_height: f32,
    /// Padding inside items.
    pub item_padding: f32,
    /// Gap between items.
    pub gap: f32,
    /// Selected item background.
    pub selected_color: Option<Color>,
    /// Hover background.
    pub hover_color: Option<Color>,
}

impl Default for ListStyle {
    fn default() -> Self {
        Self {
            item_height: 40.0,
            item_padding: 12.0,
            gap: 0.0,
            selected_color: None,
            hover_color: None,
        }
    }
}

/// A list item for rendering.
pub struct ListItem {
    /// Unique identifier for this item.
    pub id: u64,
    /// Display text.
    pub text: String,
    /// Whether this item is selected.
    pub selected: bool,
    /// Whether this item is disabled.
    pub disabled: bool,
}

impl ListItem {
    /// Create a new list item.
    pub fn new(id: u64, text: impl Into<String>) -> Self {
        Self {
            id,
            text: text.into(),
            selected: false,
            disabled: false,
        }
    }

    /// Set selected state.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Set disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// A virtualized list widget.
///
/// Only renders visible items for efficient handling of large datasets.
pub struct List {
    /// Common widget state.
    pub state: WidgetState,
    /// Custom styling.
    pub style: ListStyle,
    /// Current scroll offset.
    scroll_offset: f32,
    /// Index of hovered item.
    hovered_index: Option<usize>,
    /// Total number of items.
    item_count: usize,
    /// Selection callback.
    on_select: Option<Box<dyn Fn(u64)>>,
}

impl List {
    /// Create a new list.
    pub fn new() -> Self {
        Self {
            state: WidgetState::new(),
            style: ListStyle::default(),
            scroll_offset: 0.0,
            hovered_index: None,
            item_count: 0,
            on_select: None,
        }
    }

    /// Set the total item count (for virtualization).
    pub fn item_count(mut self, count: usize) -> Self {
        self.item_count = count;
        self
    }

    /// Set the selection callback.
    pub fn on_select<F: Fn(u64) + 'static>(mut self, callback: F) -> Self {
        self.on_select = Some(Box::new(callback));
        self
    }

    /// Get visible item range for virtualization.
    pub fn visible_range(&self) -> std::ops::Range<usize> {
        let [_, _, _, h] = self.state.bounds;
        let item_total_height = self.style.item_height + self.style.gap;

        let start = (self.scroll_offset / item_total_height).floor() as usize;
        let visible_count = (h / item_total_height).ceil() as usize + 1;
        let end = (start + visible_count).min(self.item_count);

        start..end
    }

    /// Get the Y position for an item at the given index.
    pub fn item_y(&self, index: usize) -> f32 {
        let [_, y, _, _] = self.state.bounds;
        let item_total_height = self.style.item_height + self.style.gap;
        y + (index as f32 * item_total_height) - self.scroll_offset
    }

    /// Get total content height.
    pub fn content_height(&self) -> f32 {
        let item_total_height = self.style.item_height + self.style.gap;
        self.item_count as f32 * item_total_height - self.style.gap
    }

    /// Scroll to ensure an item is visible.
    pub fn scroll_to_item(&mut self, index: usize) {
        let [_, _, _, h] = self.state.bounds;
        let item_total_height = self.style.item_height + self.style.gap;
        let item_top = index as f32 * item_total_height;
        let item_bottom = item_top + self.style.item_height;

        if item_top < self.scroll_offset {
            self.scroll_offset = item_top;
        } else if item_bottom > self.scroll_offset + h {
            self.scroll_offset = item_bottom - h;
        }
    }
}

impl Default for List {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for List {
    fn state(&self) -> &WidgetState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut WidgetState {
        &mut self.state
    }

    fn update(&mut self, input: &InputState) -> WidgetResponse {
        let mut response = WidgetResponse::none();
        let [x, y, w, h] = self.state.bounds;

        self.state.hovered = input.pointer_in_rect(x, y, w, h);

        // Handle scrolling
        if self.state.hovered && input.scroll_delta.1.abs() > 0.0 {
            let max_scroll = (self.content_height() - h).max(0.0);
            self.scroll_offset = (self.scroll_offset - input.scroll_delta.1 * 40.0)
                .clamp(0.0, max_scroll);
            response.changed = true;
        }

        // Determine hovered item
        self.hovered_index = None;
        if self.state.hovered {
            if let Some((_, py)) = input.pointer_pos {
                let item_total_height = self.style.item_height + self.style.gap;
                let relative_y = py - y + self.scroll_offset;
                let index = (relative_y / item_total_height).floor() as usize;
                if index < self.item_count {
                    self.hovered_index = Some(index);
                }
            }
        }

        response
    }

    fn render(&self, theme: &dyn Theme) -> WidgetRenderOutput {
        let mut output = WidgetRenderOutput::new();
        let [x, _, w, _] = self.state.bounds;
        let colors = theme.colors();

        let hover_color = self.style.hover_color.unwrap_or(colors.hover_overlay);
        let selected_color = self.style.selected_color.unwrap_or(colors.primary.with_alpha(0.1));

        // Render visible items only
        for index in self.visible_range() {
            let item_y = self.item_y(index);
            let is_hovered = self.hovered_index == Some(index);

            // Item background (hover state)
            if is_hovered {
                let mut item_bg = quad([x, item_y], [w, self.style.item_height], color_to_array(hover_color));
                item_bg.radii = [4.0; 4];
                output.push_quad(item_bg);
            }

            // Text would be rendered here
            let _ = selected_color; // Suppress unused warning
        }

        output
    }

    #[cfg(feature = "a11y")]
    fn accessibility(&self) -> Option<AccessibilityAttrs> {
        Some(AccessibilityAttrs {
            role: Role::List,
            ..Default::default()
        })
    }
}
