//! Configuration options for different overlay types.
//!
//! Each overlay type (tooltip, dropdown, modal) has its own options struct
//! with sensible defaults matching platform conventions.

use lumina::Transition;

use super::types::{Alignment, ModalBackdrop};

/// Options for tooltip overlays.
#[derive(Debug, Clone)]
pub struct TooltipOptions {
    /// Delay before showing tooltip (milliseconds).
    /// Default: 500ms (matches macOS/Windows conventions).
    pub delay_ms: u32,

    /// Offset from cursor position.
    /// Default: 8.0 pixels.
    pub offset: f32,

    /// Preferred alignment relative to cursor.
    /// Default: `Alignment::BottomStart`.
    pub alignment: Alignment,

    /// Whether to auto-flip if tooltip would clip viewport.
    /// Default: true.
    pub flip: bool,

    /// Enter animation.
    /// Default: `Transition::SNAPPY`.
    pub enter_transition: Transition,

    /// Exit animation.
    /// Default: `Transition::SNAPPY`.
    pub exit_transition: Transition,
}

impl Default for TooltipOptions {
    fn default() -> Self {
        Self {
            delay_ms: 500,
            offset: 8.0,
            alignment: Alignment::BottomStart,
            flip: true,
            enter_transition: Transition::SNAPPY,
            exit_transition: Transition::SNAPPY,
        }
    }
}

impl TooltipOptions {
    /// Creates tooltip options with no delay (instant show).
    pub fn instant() -> Self {
        Self {
            delay_ms: 0,
            ..Default::default()
        }
    }

    /// Sets the show delay in milliseconds.
    pub fn delay(mut self, ms: u32) -> Self {
        self.delay_ms = ms;
        self
    }

    /// Sets the offset from cursor/anchor.
    pub fn offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }

    /// Sets the preferred alignment.
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Disables auto-flip behavior.
    pub fn no_flip(mut self) -> Self {
        self.flip = false;
        self
    }
}

/// Options for dropdown/popover overlays.
#[derive(Debug, Clone)]
pub struct DropdownOptions {
    /// Preferred alignment relative to anchor.
    /// Default: `Alignment::BottomStart`.
    pub preferred: Alignment,

    /// Whether to flip alignment if dropdown would clip viewport.
    /// Default: true.
    pub flip: bool,

    /// Gap between anchor and dropdown edge.
    /// Default: 4.0 pixels.
    pub offset: f32,

    /// Whether to show an arrow pointing to anchor.
    /// Default: false.
    pub arrow: bool,

    /// Arrow size if shown.
    /// Default: 8.0 pixels.
    pub arrow_size: f32,

    /// Whether clicking outside dismisses the dropdown.
    /// Default: true.
    pub dismiss_on_outside: bool,

    /// Whether Escape key dismisses the dropdown.
    /// Default: true.
    pub dismiss_on_escape: bool,

    /// Enter animation.
    /// Default: `Transition::SNAPPY`.
    pub enter_transition: Transition,

    /// Exit animation.
    /// Default: `Transition::SNAPPY`.
    pub exit_transition: Transition,
}

impl Default for DropdownOptions {
    fn default() -> Self {
        Self {
            preferred: Alignment::BottomStart,
            flip: true,
            offset: 4.0,
            arrow: false,
            arrow_size: 8.0,
            dismiss_on_outside: true,
            dismiss_on_escape: true,
            enter_transition: Transition::SNAPPY,
            exit_transition: Transition::SNAPPY,
        }
    }
}

impl DropdownOptions {
    /// Sets the preferred alignment.
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.preferred = alignment;
        self
    }

    /// Sets the offset from anchor.
    pub fn offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }

    /// Enables arrow pointing to anchor.
    pub fn with_arrow(mut self) -> Self {
        self.arrow = true;
        self
    }

    /// Sets arrow size (implies `with_arrow`).
    pub fn arrow_size(mut self, size: f32) -> Self {
        self.arrow = true;
        self.arrow_size = size;
        self
    }

    /// Disables auto-flip behavior.
    pub fn no_flip(mut self) -> Self {
        self.flip = false;
        self
    }

    /// Prevents click-outside from dismissing.
    pub fn sticky(mut self) -> Self {
        self.dismiss_on_outside = false;
        self
    }
}

/// Options for modal/dialog overlays.
#[derive(Debug, Clone)]
pub struct ModalOptions {
    /// Backdrop effect behind the modal.
    /// Default: `ModalBackdrop::Scrim` (50% black).
    pub backdrop: ModalBackdrop,

    /// Whether Escape key dismisses the modal.
    /// Default: true.
    pub dismiss_on_escape: bool,

    /// Whether clicking outside (on backdrop) dismisses the modal.
    /// Default: false (modals typically require explicit close).
    pub dismiss_on_outside: bool,

    /// Whether to trap focus within the modal (Tab cycles within).
    /// Default: true.
    pub trap_focus: bool,

    /// Enter animation.
    /// Default: `Transition::SMOOTH`.
    pub enter_transition: Transition,

    /// Exit animation.
    /// Default: `Transition::SMOOTH`.
    pub exit_transition: Transition,
}

impl Default for ModalOptions {
    fn default() -> Self {
        Self {
            backdrop: ModalBackdrop::default(),
            dismiss_on_escape: true,
            dismiss_on_outside: false,
            trap_focus: true,
            enter_transition: Transition::SNAPPY,
            exit_transition: Transition::SNAPPY,
        }
    }
}

impl ModalOptions {
    /// Creates modal options with blur backdrop.
    pub fn blurred(radius: f32) -> Self {
        Self {
            backdrop: ModalBackdrop::blur(radius),
            ..Default::default()
        }
    }

    /// Creates modal options with no backdrop.
    pub fn transparent() -> Self {
        Self {
            backdrop: ModalBackdrop::None,
            ..Default::default()
        }
    }

    /// Sets the backdrop effect.
    pub fn backdrop(mut self, backdrop: ModalBackdrop) -> Self {
        self.backdrop = backdrop;
        self
    }

    /// Allows clicking outside to dismiss.
    pub fn dismiss_on_outside(mut self) -> Self {
        self.dismiss_on_outside = true;
        self
    }

    /// Prevents Escape from dismissing.
    pub fn no_escape_dismiss(mut self) -> Self {
        self.dismiss_on_escape = false;
        self
    }

    /// Disables focus trapping (unusual, use with caution).
    pub fn no_focus_trap(mut self) -> Self {
        self.trap_focus = false;
        self
    }

    /// Uses a bouncy enter animation.
    pub fn bouncy(mut self) -> Self {
        self.enter_transition = Transition::BOUNCY;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_defaults() {
        let opts = TooltipOptions::default();
        assert_eq!(opts.delay_ms, 500);
        assert_eq!(opts.offset, 8.0);
        assert!(opts.flip);
    }

    #[test]
    fn tooltip_instant() {
        let opts = TooltipOptions::instant();
        assert_eq!(opts.delay_ms, 0);
    }

    #[test]
    fn dropdown_defaults() {
        let opts = DropdownOptions::default();
        assert_eq!(opts.preferred, Alignment::BottomStart);
        assert!(opts.flip);
        assert!(!opts.arrow);
        assert!(opts.dismiss_on_outside);
    }

    #[test]
    fn dropdown_with_arrow() {
        let opts = DropdownOptions::default().with_arrow().arrow_size(12.0);
        assert!(opts.arrow);
        assert_eq!(opts.arrow_size, 12.0);
    }

    #[test]
    fn modal_defaults() {
        let opts = ModalOptions::default();
        assert!(opts.trap_focus);
        assert!(opts.dismiss_on_escape);
        assert!(!opts.dismiss_on_outside);
    }

    #[test]
    fn modal_blurred() {
        let opts = ModalOptions::blurred(20.0);
        match opts.backdrop {
            ModalBackdrop::Blur { radius, tint } => {
                assert_eq!(radius, 20.0);
                assert!(tint.is_none());
            }
            _ => panic!("Expected blur backdrop"),
        }
    }
}
