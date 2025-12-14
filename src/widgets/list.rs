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
    /// Index of selected item (keyboard navigation).
    selected_index: Option<usize>,
    /// Total number of items.
    item_count: usize,
    /// Selection callback.
    on_select: Option<Box<dyn Fn(u64)>>,
    /// Activation callback (Enter pressed on item).
    on_activate: Option<Box<dyn Fn(usize)>>,
}

impl List {
    /// Create a new list.
    pub fn new() -> Self {
        Self {
            state: WidgetState::new(),
            style: ListStyle::default(),
            scroll_offset: 0.0,
            hovered_index: None,
            selected_index: None,
            item_count: 0,
            on_select: None,
            on_activate: None,
        }
    }

    /// Set the total item count (for virtualization).
    pub fn item_count(mut self, count: usize) -> Self {
        self.item_count = count;
        self
    }

    /// Set the selection callback (called when selection changes via click).
    pub fn on_select<F: Fn(u64) + 'static>(mut self, callback: F) -> Self {
        self.on_select = Some(Box::new(callback));
        self
    }

    /// Set the activation callback (called when Enter is pressed on selected item).
    pub fn on_activate<F: Fn(usize) + 'static>(mut self, callback: F) -> Self {
        self.on_activate = Some(Box::new(callback));
        self
    }

    /// Get the currently selected index.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    /// Set the selected index.
    pub fn set_selected(&mut self, index: Option<usize>) {
        self.selected_index = index;
        if let Some(idx) = index {
            if idx < self.item_count {
                self.scroll_to_item(idx);
            }
        }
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
        use crate::input::KeyCode;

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

        // Handle click to select
        if self.state.hovered && input.pointer_just_released {
            if let Some(index) = self.hovered_index {
                self.selected_index = Some(index);
                response.changed = true;
                response.clicked = true;
            }
        }

        // Handle keyboard navigation when focused
        if self.state.focused && self.item_count > 0 {
            let page_size = (h / (self.style.item_height + self.style.gap)).floor() as usize;

            for key in &input.keys_pressed {
                match key {
                    KeyCode::Down => {
                        let new_index = match self.selected_index {
                            Some(idx) => (idx + 1).min(self.item_count - 1),
                            None => 0,
                        };
                        self.selected_index = Some(new_index);
                        self.scroll_to_item(new_index);
                        response.changed = true;
                    }
                    KeyCode::Up => {
                        let new_index = match self.selected_index {
                            Some(idx) => idx.saturating_sub(1),
                            None => 0,
                        };
                        self.selected_index = Some(new_index);
                        self.scroll_to_item(new_index);
                        response.changed = true;
                    }
                    KeyCode::Home => {
                        self.selected_index = Some(0);
                        self.scroll_to_item(0);
                        response.changed = true;
                    }
                    KeyCode::End => {
                        let last = self.item_count.saturating_sub(1);
                        self.selected_index = Some(last);
                        self.scroll_to_item(last);
                        response.changed = true;
                    }
                    KeyCode::PageDown => {
                        let new_index = match self.selected_index {
                            Some(idx) => (idx + page_size).min(self.item_count - 1),
                            None => page_size.min(self.item_count - 1),
                        };
                        self.selected_index = Some(new_index);
                        self.scroll_to_item(new_index);
                        response.changed = true;
                    }
                    KeyCode::PageUp => {
                        let new_index = match self.selected_index {
                            Some(idx) => idx.saturating_sub(page_size),
                            None => 0,
                        };
                        self.selected_index = Some(new_index);
                        self.scroll_to_item(new_index);
                        response.changed = true;
                    }
                    KeyCode::Enter | KeyCode::Space => {
                        if let Some(index) = self.selected_index {
                            if let Some(callback) = &self.on_activate {
                                callback(index);
                            }
                            response.clicked = true;
                        }
                    }
                    _ => {}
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
        let selected_color = self.style.selected_color.unwrap_or(colors.primary.with_alpha(0.15));

        // Render visible items only
        for index in self.visible_range() {
            let item_y = self.item_y(index);
            let is_hovered = self.hovered_index == Some(index);
            let is_selected = self.selected_index == Some(index);

            // Item background (selected has priority over hover)
            if is_selected {
                let mut item_bg = quad([x, item_y], [w, self.style.item_height], color_to_array(selected_color));
                item_bg.radii = [4.0; 4];
                output.push_quad(item_bg);
            } else if is_hovered {
                let mut item_bg = quad([x, item_y], [w, self.style.item_height], color_to_array(hover_color));
                item_bg.radii = [4.0; 4];
                output.push_quad(item_bg);
            }

            // Text would be rendered here using TextInstance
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{InputEvent, KeyCode, Modifiers};

    #[test]
    fn list_keyboard_navigation() {
        let mut list = List::new().item_count(10);
        list.state.bounds = [0.0, 0.0, 200.0, 200.0]; // 5 items visible at 40px each
        list.state.focused = true;

        let mut input = InputState::new();

        // Down arrow should select first item when none selected
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Down,
            modifiers: Modifiers::default(),
        });
        let response = list.update(&input);
        assert!(response.changed);
        assert_eq!(list.selected_index(), Some(0));

        // Down again should select second item
        input.begin_frame();
        input.handle_event(&InputEvent::KeyUp {
            key: KeyCode::Down,
            modifiers: Modifiers::default(),
        });
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Down,
            modifiers: Modifiers::default(),
        });
        list.update(&input);
        assert_eq!(list.selected_index(), Some(1));

        // Up should go back to first
        input.begin_frame();
        input.handle_event(&InputEvent::KeyUp {
            key: KeyCode::Down,
            modifiers: Modifiers::default(),
        });
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Up,
            modifiers: Modifiers::default(),
        });
        list.update(&input);
        assert_eq!(list.selected_index(), Some(0));
    }

    #[test]
    fn list_home_end_keys() {
        let mut list = List::new().item_count(10);
        list.state.bounds = [0.0, 0.0, 200.0, 200.0];
        list.state.focused = true;
        list.selected_index = Some(5); // Start in middle

        let mut input = InputState::new();

        // Home should go to first item
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Home,
            modifiers: Modifiers::default(),
        });
        list.update(&input);
        assert_eq!(list.selected_index(), Some(0));

        // End should go to last item
        input.begin_frame();
        input.handle_event(&InputEvent::KeyUp {
            key: KeyCode::Home,
            modifiers: Modifiers::default(),
        });
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::End,
            modifiers: Modifiers::default(),
        });
        list.update(&input);
        assert_eq!(list.selected_index(), Some(9));
    }

    #[test]
    fn list_unfocused_ignores_keyboard() {
        let mut list = List::new().item_count(10);
        list.state.bounds = [0.0, 0.0, 200.0, 200.0];
        list.state.focused = false;

        let mut input = InputState::new();
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Down,
            modifiers: Modifiers::default(),
        });
        let response = list.update(&input);

        assert!(!response.changed);
        assert_eq!(list.selected_index(), None);
    }

    #[test]
    fn list_navigation_bounds() {
        let mut list = List::new().item_count(5);
        list.state.bounds = [0.0, 0.0, 200.0, 200.0];
        list.state.focused = true;
        list.selected_index = Some(0);

        let mut input = InputState::new();

        // Up at first item should stay at 0
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Up,
            modifiers: Modifiers::default(),
        });
        list.update(&input);
        assert_eq!(list.selected_index(), Some(0));

        // Go to last item
        list.selected_index = Some(4);
        input.begin_frame();
        input.handle_event(&InputEvent::KeyUp {
            key: KeyCode::Up,
            modifiers: Modifiers::default(),
        });
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Down,
            modifiers: Modifiers::default(),
        });
        list.update(&input);
        // Down at last item should stay at 4
        assert_eq!(list.selected_index(), Some(4));
    }
}
