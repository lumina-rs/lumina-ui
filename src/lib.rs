//! # Lumina UI
//!
//! Production-ready UI widgets built on the [Lumina](https://github.com/example/lumina) compositor.
//!
//! While Lumina provides the rendering foundation (SDF shapes, text, layout, effects),
//! this crate provides the interactive components that make up a complete UI:
//!
//! - **Text Input**: Full-featured text editing with IME support for international input
//! - **Buttons**: Pressable elements with hover/active states and spring animations
//! - **Sliders**: Value selectors with customizable ranges and spring physics
//! - **Lists**: Virtualized scrolling lists for large datasets
//! - **Panels**: Container widgets with glass effects and shadows
//!
//! ## Philosophy
//!
//! This crate follows Lumina's core principles:
//!
//! 1. **Accessibility First**: All widgets support screen readers via AccessKit (when `a11y` feature enabled)
//! 2. **International by Default**: IME support for CJK and other input methods
//! 3. **Performance**: Minimal allocations, efficient updates, virtualized rendering
//! 4. **Predictable**: Clear state management, no hidden side effects
//!
//! ## Quick Start
//!
//! ```ignore
//! use lumina_ui::{TextInput, Button, Theme};
//! use lumina::{Signal, View};
//!
//! // Create reactive state
//! let username = Signal::new(String::new());
//! let submitted = Signal::new(false);
//!
//! // Build UI with widgets
//! let login_form = View::column([
//!     TextInput::new()
//!         .placeholder("Username")
//!         .bind(&username)
//!         .build(),
//!     Button::new("Login")
//!         .on_click(|| submitted.set(true))
//!         .build(),
//! ]);
//! ```
//!
//! ## Feature Flags
//!
//! Enable only what you need for minimal binary size:
//!
//! ```toml
//! [dependencies]
//! lumina-ui = { version = "0.1", default-features = false, features = ["text-input", "buttons"] }
//! ```
//!
//! ### Build Profiles
//!
//! | Profile | Features | Use Case |
//! |---------|----------|----------|
//! | `default` | `full`, `a11y` | Desktop apps with accessibility |
//! | `desktop` | `full`, `a11y`, `ime` | Full desktop experience |
//! | `embedded` | `core` | Embedded systems (Pi, kiosks) |
//! | `embedded-minimal` | `buttons`, `panels` | Minimal embedded UI |
//!
//! ### Embedded Usage
//!
//! For embedded systems, use the `memory` module for allocation-free rendering:
//!
//! ```ignore
//! use lumina_ui::memory::{StaticBuffer, StaticRenderOutput};
//!
//! // Fixed-size output buffer - no heap allocation during rendering
//! let mut output: StaticRenderOutput<200, 50> = StaticRenderOutput::new();
//!
//! // Render widgets into static buffer
//! output.push_quad(quad)?;
//!
//! // Clear for next frame (O(1))
//! output.clear();
//! ```

#![warn(missing_docs)]
#![warn(clippy::all)]
#![deny(unsafe_code)]

// Core widget trait and types
mod widget;
pub use widget::{Widget, WidgetId, WidgetState, WidgetResponse, WidgetRenderOutput, PositionedTextLayout, CursorStyle};

// Animation utilities (springs, tweens)
pub mod animation;
pub use animation::{Spring, Spring2D, Tween};

// Text rendering helpers
pub mod text;
pub use text::{TextLayout, TextAlign, TextVerticalAlign};

// Memory utilities for embedded/allocation-free rendering
pub mod memory;
pub use memory::{StaticVec, StaticBuffer, StaticRenderOutput, BufferFullError};

// Input handling (keyboard, mouse, touch, IME)
pub mod input;
pub use input::{InputEvent, InputState, KeyCode, Modifiers};

// Focus management
pub mod focus;
pub use focus::{FocusManager, FocusDirection, Focusable};

// Theming system
pub mod theme;
pub use theme::{
    Theme, ThemeColors, ThemeSpacing, ThemeRadii, ThemeAnimation, DefaultTheme,
    // Production themes
    FrostedTheme, frosted_palette,
    // Widget-specific theme configurations
    ButtonTheme, TextInputTheme, CheckboxTheme, SliderTheme,
    LabelTheme, PanelTheme, ListTheme, ScrollViewTheme,
};

// Layout helpers
pub mod layout;
pub use layout::{vstack, hstack, zstack, spacer, divider, label, VStack, HStack, ZStack, Spacer, Divider, Label as LabelView};

// Widget implementations
pub mod widgets;

// New View-based widget exports
pub use widgets::{button, Button, ButtonTextInfo, ButtonVariant};

// Legacy Widget trait-based exports (to be removed)
pub use widgets::{
    button::Button as LegacyButton,
    button::ButtonStyle as LegacyButtonStyle,
    button::ButtonState as LegacyButtonState,
    label::{Label, LabelStyle},
    text_input::{TextInput, TextInputStyle, TextInputState},
    slider::{Slider, SliderStyle, SliderState},
    panel::{Panel, PanelStyle},
    scroll_view::{ScrollView, ScrollViewStyle, ScrollViewState},
    checkbox::{Checkbox, CheckboxStyle, CheckboxState},
    list::{List, ListStyle, ListItem},
};

// IME support (composition, candidates)
#[cfg(feature = "ime")]
pub mod ime;
#[cfg(feature = "ime")]
pub use ime::{ImeState, ImeEvent, CompositionText};

/// Library version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Prelude for convenient imports
pub mod prelude {
    //! Convenient imports for common usage.
    //!
    //! ```ignore
    //! use lumina_ui::prelude::*;
    //! ```

    pub use crate::{
        // Core widget infrastructure (legacy - being phased out)
        Widget, WidgetId, WidgetState, WidgetResponse, WidgetRenderOutput, CursorStyle,
        InputEvent, InputState, KeyCode, Modifiers,
        FocusManager, FocusDirection, Focusable,
        // Animation
        Spring, Spring2D, Tween,
        // Text helpers
        TextLayout, TextAlign, TextVerticalAlign,
        text::{position_text_centered, position_text, estimate_text_width_default},
        // Core theming
        Theme, DefaultTheme, ThemeColors,
        // Widget-specific theming
        ButtonTheme, TextInputTheme, CheckboxTheme, SliderTheme,
        LabelTheme, PanelTheme, ListTheme, ScrollViewTheme,
        // New View-based widgets
        button, Button, ButtonVariant,
        // Layout helpers including label
        label, LabelView,
        // Legacy widgets (to be replaced)
        Label, TextInput, Slider, Panel, ScrollView, Checkbox, List,
        // Memory utilities for embedded
        StaticVec, StaticBuffer, StaticRenderOutput, BufferFullError,
    };

    // Re-export commonly used lumina types
    pub use lumina::{
        View, Style, Color, Signal, Effect, Computed,
        QuadInstance, TextInstance, EventResult,
    };
}

/// Embedded-specific prelude with minimal imports.
///
/// Use this for embedded systems where binary size matters:
///
/// ```ignore
/// use lumina_ui::embedded::*;
/// ```
pub mod embedded {
    //! Minimal imports for embedded systems.
    //!
    //! This module re-exports only what's needed for embedded UIs,
    //! keeping imports minimal and binary size small.

    pub use crate::{
        // Core types
        Widget, WidgetId, WidgetState, WidgetResponse, WidgetRenderOutput,
        // Memory utilities (essential for embedded)
        StaticVec, StaticBuffer, StaticRenderOutput, BufferFullError,
        // Input
        InputEvent, InputState, KeyCode, Modifiers,
        // Focus
        FocusManager, FocusDirection,
        // Theming (minimal)
        Theme, DefaultTheme,
    };

    // Core widgets suitable for embedded
    #[cfg(feature = "buttons")]
    pub use crate::widgets::button::{Button, ButtonStyle, ButtonState};

    #[cfg(feature = "panels")]
    pub use crate::widgets::panel::{Panel, PanelStyle};

    #[cfg(feature = "sliders")]
    pub use crate::widgets::slider::{Slider, SliderStyle, SliderState};

    #[cfg(feature = "checkbox")]
    pub use crate::widgets::checkbox::{Checkbox, CheckboxStyle, CheckboxState};

    // Re-export essential lumina types
    pub use lumina::{Color, QuadInstance};
}
