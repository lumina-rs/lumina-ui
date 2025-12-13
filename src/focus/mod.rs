//! Focus management for keyboard navigation.
//!
//! This module provides focus tracking and keyboard navigation between widgets.
//! It supports Tab/Shift+Tab navigation, arrow key navigation, and programmatic
//! focus control.

use crate::widget::WidgetId;

/// Direction for focus movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusDirection {
    /// Move to the next focusable widget (Tab).
    Next,
    /// Move to the previous focusable widget (Shift+Tab).
    Previous,
    /// Move focus up (arrow key).
    Up,
    /// Move focus down (arrow key).
    Down,
    /// Move focus left (arrow key).
    Left,
    /// Move focus right (arrow key).
    Right,
}

/// Trait for widgets that can receive focus.
pub trait Focusable {
    /// Get the widget's ID for focus tracking.
    fn focus_id(&self) -> WidgetId;

    /// Whether this widget can currently receive focus.
    fn can_focus(&self) -> bool {
        true
    }

    /// Called when this widget gains focus.
    fn on_focus(&mut self) {}

    /// Called when this widget loses focus.
    fn on_blur(&mut self) {}
}

/// Manages focus state and navigation between widgets.
#[derive(Debug, Default)]
pub struct FocusManager {
    /// Currently focused widget ID.
    focused: Option<WidgetId>,
    /// Ordered list of focusable widget IDs.
    focus_order: Vec<WidgetId>,
    /// Whether focus ring should be visible (keyboard navigation active).
    show_focus_ring: bool,
}

impl FocusManager {
    /// Create a new focus manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Get the currently focused widget ID.
    pub fn focused(&self) -> Option<WidgetId> {
        self.focused
    }

    /// Check if a specific widget is focused.
    pub fn is_focused(&self, id: WidgetId) -> bool {
        self.focused == Some(id)
    }

    /// Whether the focus ring should be visible.
    ///
    /// This is typically true after keyboard navigation and false after
    /// mouse interaction, following platform conventions.
    pub fn show_focus_ring(&self) -> bool {
        self.show_focus_ring
    }

    /// Set focus to a specific widget.
    pub fn set_focus(&mut self, id: WidgetId) {
        self.focused = Some(id);
    }

    /// Clear focus (no widget focused).
    pub fn clear_focus(&mut self) {
        self.focused = None;
    }

    /// Register a widget in the focus order.
    ///
    /// Widgets should be registered in visual/tab order.
    pub fn register(&mut self, id: WidgetId) {
        if !self.focus_order.contains(&id) {
            self.focus_order.push(id);
        }
    }

    /// Unregister a widget from the focus order.
    pub fn unregister(&mut self, id: WidgetId) {
        self.focus_order.retain(|&i| i != id);
        if self.focused == Some(id) {
            self.focused = None;
        }
    }

    /// Clear all registered widgets.
    pub fn clear(&mut self) {
        self.focus_order.clear();
        self.focused = None;
    }

    /// Move focus in the given direction.
    ///
    /// Returns the newly focused widget ID, if any.
    pub fn move_focus(&mut self, direction: FocusDirection) -> Option<WidgetId> {
        self.show_focus_ring = true;

        if self.focus_order.is_empty() {
            return None;
        }

        let current_index = self.focused
            .and_then(|id| self.focus_order.iter().position(|&i| i == id));

        let new_index = match direction {
            FocusDirection::Next => {
                match current_index {
                    Some(i) => (i + 1) % self.focus_order.len(),
                    None => 0,
                }
            }
            FocusDirection::Previous => {
                match current_index {
                    Some(i) => {
                        if i == 0 {
                            self.focus_order.len() - 1
                        } else {
                            i - 1
                        }
                    }
                    None => self.focus_order.len() - 1,
                }
            }
            // Arrow key navigation would need layout information
            // For now, treat like Tab
            FocusDirection::Down | FocusDirection::Right => {
                match current_index {
                    Some(i) => (i + 1) % self.focus_order.len(),
                    None => 0,
                }
            }
            FocusDirection::Up | FocusDirection::Left => {
                match current_index {
                    Some(i) => {
                        if i == 0 {
                            self.focus_order.len() - 1
                        } else {
                            i - 1
                        }
                    }
                    None => self.focus_order.len() - 1,
                }
            }
        };

        let new_focus = self.focus_order.get(new_index).copied();
        self.focused = new_focus;
        new_focus
    }

    /// Handle a mouse click, hiding the focus ring.
    pub fn on_mouse_interaction(&mut self) {
        self.show_focus_ring = false;
    }

    /// Handle a keyboard interaction, showing the focus ring.
    pub fn on_keyboard_interaction(&mut self) {
        self.show_focus_ring = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_manager_navigation() {
        let mut fm = FocusManager::new();
        let id1 = WidgetId::new();
        let id2 = WidgetId::new();
        let id3 = WidgetId::new();

        fm.register(id1);
        fm.register(id2);
        fm.register(id3);

        // Initial focus
        assert_eq!(fm.move_focus(FocusDirection::Next), Some(id1));
        assert_eq!(fm.focused(), Some(id1));

        // Tab forward
        assert_eq!(fm.move_focus(FocusDirection::Next), Some(id2));
        assert_eq!(fm.move_focus(FocusDirection::Next), Some(id3));

        // Wrap around
        assert_eq!(fm.move_focus(FocusDirection::Next), Some(id1));

        // Tab backward
        assert_eq!(fm.move_focus(FocusDirection::Previous), Some(id3));
    }

    #[test]
    fn focus_manager_set_focus() {
        let mut fm = FocusManager::new();
        let id1 = WidgetId::new();
        let id2 = WidgetId::new();

        fm.register(id1);
        fm.register(id2);

        fm.set_focus(id2);
        assert!(fm.is_focused(id2));
        assert!(!fm.is_focused(id1));
    }

    #[test]
    fn focus_ring_visibility() {
        let mut fm = FocusManager::new();
        let id = WidgetId::new();
        fm.register(id);

        assert!(!fm.show_focus_ring());

        fm.move_focus(FocusDirection::Next);
        assert!(fm.show_focus_ring());

        fm.on_mouse_interaction();
        assert!(!fm.show_focus_ring());

        fm.on_keyboard_interaction();
        assert!(fm.show_focus_ring());
    }
}
