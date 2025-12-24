//! Theming system for consistent widget styling.
//!
//! Themes define colors, spacing, typography, and other visual properties
//! that widgets use for rendering. The default theme provides a clean,
//! accessible baseline that can be customized.
//!
//! # Available Themes
//!
//! | Theme | Description |
//! |-------|-------------|
//! | [`FrostedTheme`] | Light mode with Apple-inspired glassmorphism |
//! | [`ObsidianTheme`] | Dark mode with vibrancy and depth |
//! | [`DefaultTheme`] | Clean, accessible baseline theme |
//!
//! # Choosing a Theme
//!
//! ```ignore
//! use lumina_ui::{FrostedTheme, ObsidianTheme};
//!
//! // Light mode
//! let light = FrostedTheme::new();
//!
//! // Dark mode
//! let dark = ObsidianTheme::new();
//!
//! // Use with widgets
//! let btn = button("Save").theme(&dark).build();
//! ```
//!
//! # Widget-Specific Theming
//!
//! Each widget type has its own theme configuration, allowing fine-grained
//! customization without creating custom widget implementations:
//!
//! ```ignore
//! use lumina_ui::{FrostedTheme, ButtonTheme};
//! use lumina::Color;
//!
//! // Use Frosted theme for Apple-style UI
//! let theme = FrostedTheme::new();
//!
//! // Or customize the default theme
//! let theme = DefaultTheme {
//!     button: ButtonTheme {
//!         corner_radius: 20.0,  // Pill-shaped buttons
//!         primary_background: Some(Color::from_hex(0x7C3AED)),  // Purple
//!         ..Default::default()
//!     },
//!     ..Default::default()
//! };
//! ```

mod frosted;
mod obsidian;

pub use frosted::{palette as frosted_palette, FrostedTheme};
pub use obsidian::{palette as obsidian_palette, ObsidianTheme};

use lumina::Color;

/// Theme colors for widget rendering.
#[derive(Debug, Clone)]
pub struct ThemeColors {
    /// Primary brand color (buttons, selections).
    pub primary: Color,
    /// Secondary/accent color.
    pub secondary: Color,
    /// Background color for surfaces.
    pub background: Color,
    /// Elevated surface background (cards, dialogs).
    pub surface: Color,
    /// Primary text color.
    pub text: Color,
    /// Secondary/muted text color.
    pub text_secondary: Color,
    /// Disabled element color.
    pub disabled: Color,
    /// Error/danger color.
    pub error: Color,
    /// Success/positive color.
    pub success: Color,
    /// Warning color.
    pub warning: Color,
    /// Border color.
    pub border: Color,
    /// Focus ring color.
    pub focus_ring: Color,
    /// Hover overlay color (typically semi-transparent).
    pub hover_overlay: Color,
    /// Press overlay color.
    pub press_overlay: Color,
}

impl Default for ThemeColors {
    fn default() -> Self {
        Self {
            // Modern, accessible defaults
            primary: Color::from_hex(0x0066CC),        // Blue
            secondary: Color::from_hex(0x6B7280),      // Gray
            background: Color::from_hex(0xFFFFFF),     // White
            surface: Color::from_hex(0xF9FAFB),        // Light gray
            text: Color::from_hex(0x111827),           // Near black
            text_secondary: Color::from_hex(0x6B7280), // Medium gray
            disabled: Color::from_hex(0xD1D5DB),       // Light gray
            error: Color::from_hex(0xDC2626),          // Red
            success: Color::from_hex(0x059669),        // Green
            warning: Color::from_hex(0xD97706),        // Amber
            border: Color::from_hex(0xE5E7EB),         // Light border
            focus_ring: Color::from_hex(0x3B82F6).with_alpha(0.5), // Blue with alpha
            hover_overlay: Color::BLACK.with_alpha(0.04),
            press_overlay: Color::BLACK.with_alpha(0.08),
        }
    }
}

/// Theme spacing values (in logical pixels).
#[derive(Debug, Clone)]
pub struct ThemeSpacing {
    /// Extra small spacing (2px).
    pub xs: f32,
    /// Small spacing (4px).
    pub sm: f32,
    /// Medium spacing (8px).
    pub md: f32,
    /// Large spacing (16px).
    pub lg: f32,
    /// Extra large spacing (24px).
    pub xl: f32,
    /// Extra extra large spacing (32px).
    pub xxl: f32,
}

impl Default for ThemeSpacing {
    fn default() -> Self {
        Self {
            xs: 2.0,
            sm: 4.0,
            md: 8.0,
            lg: 16.0,
            xl: 24.0,
            xxl: 32.0,
        }
    }
}

/// Theme border radii (in logical pixels).
#[derive(Debug, Clone)]
pub struct ThemeRadii {
    /// No rounding.
    pub none: f32,
    /// Small rounding (2px).
    pub sm: f32,
    /// Medium rounding (4px).
    pub md: f32,
    /// Large rounding (8px).
    pub lg: f32,
    /// Extra large rounding (12px).
    pub xl: f32,
    /// Full/pill rounding (9999px).
    pub full: f32,
}

impl Default for ThemeRadii {
    fn default() -> Self {
        Self {
            none: 0.0,
            sm: 2.0,
            md: 4.0,
            lg: 8.0,
            xl: 12.0,
            full: 9999.0,
        }
    }
}

/// Animation timing values (in seconds).
#[derive(Debug, Clone)]
pub struct ThemeAnimation {
    /// Fast animation (0.1s).
    pub fast: f32,
    /// Normal animation (0.2s).
    pub normal: f32,
    /// Slow animation (0.3s).
    pub slow: f32,
    /// Spring stiffness for physics animations.
    pub spring_stiffness: f32,
    /// Spring damping for physics animations.
    pub spring_damping: f32,
}

impl Default for ThemeAnimation {
    fn default() -> Self {
        Self {
            fast: 0.1,
            normal: 0.2,
            slow: 0.3,
            spring_stiffness: 300.0,
            spring_damping: 20.0,
        }
    }
}

/// Focus ring style configuration.
///
/// Controls the appearance of keyboard focus indicators across widgets.
/// Focus rings are critical for accessibility, making it clear which
/// element has keyboard focus.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::theme::FocusRingTheme;
/// use lumina::Color;
///
/// let focus = FocusRingTheme {
///     width: 3.0,
///     offset: 2.0,
///     color: Color::from_hex(0x007AFF).with_alpha(0.5),
///     corner_radius_offset: 2.0,
///     ..Default::default()
/// };
/// ```
#[derive(Debug, Clone)]
pub struct FocusRingTheme {
    /// Width of the focus ring border.
    pub width: f32,
    /// Offset from the element edge (positive = outward).
    pub offset: f32,
    /// Color of the focus ring.
    pub color: Color,
    /// Additional corner radius added to the element's radius.
    /// The focus ring's corner radius = element radius + this offset.
    pub corner_radius_offset: f32,
    /// Color for destructive/danger elements (e.g., delete buttons).
    pub danger_color: Color,
    /// Whether focus ring should only show on keyboard navigation.
    /// When true, clicking an element won't show the focus ring.
    pub keyboard_only: bool,
}

impl Default for FocusRingTheme {
    fn default() -> Self {
        Self {
            width: 3.0,
            offset: 2.0,
            color: Color::from_hex(0x007AFF).with_alpha(0.5),
            corner_radius_offset: 2.0,
            danger_color: Color::from_hex(0xFF3B30).with_alpha(0.4),
            keyboard_only: true,
        }
    }
}

// =============================================================================
// Widget-Specific Theme Configurations
// =============================================================================

/// Button widget theme configuration.
#[derive(Debug, Clone)]
pub struct ButtonTheme {
    /// Button height in logical pixels.
    pub height: f32,
    /// Horizontal padding inside buttons.
    pub padding_horizontal: f32,
    /// Vertical padding inside buttons.
    pub padding_vertical: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Border width.
    pub border_width: f32,
    /// Primary variant background color.
    pub primary_background: Option<Color>,
    /// Primary variant text color.
    pub primary_text: Option<Color>,
    /// Secondary variant background color.
    pub secondary_background: Option<Color>,
    /// Secondary variant text color.
    pub secondary_text: Option<Color>,
    /// Ghost variant hover background.
    pub ghost_hover_background: Option<Color>,
    /// Disabled background color.
    pub disabled_background: Option<Color>,
    /// Disabled text color.
    pub disabled_text: Option<Color>,
    /// Font size.
    pub font_size: f32,
}

impl Default for ButtonTheme {
    fn default() -> Self {
        Self {
            height: 36.0,
            padding_horizontal: 16.0,
            padding_vertical: 8.0,
            corner_radius: 6.0,
            border_width: 1.0,
            primary_background: None, // Uses theme.colors.primary
            primary_text: None,       // Uses theme.colors.background
            secondary_background: None,
            secondary_text: None,
            ghost_hover_background: None,
            disabled_background: None,
            disabled_text: None,
            font_size: 14.0,
        }
    }
}

/// Text input widget theme configuration.
#[derive(Debug, Clone)]
pub struct TextInputTheme {
    /// Input height in logical pixels.
    pub height: f32,
    /// Horizontal padding.
    pub padding_horizontal: f32,
    /// Vertical padding.
    pub padding_vertical: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Border width.
    pub border_width: f32,
    /// Background color.
    pub background: Option<Color>,
    /// Border color when unfocused.
    pub border_color: Option<Color>,
    /// Border color when focused.
    pub focus_border_color: Option<Color>,
    /// Text color.
    pub text_color: Option<Color>,
    /// Placeholder text color.
    pub placeholder_color: Option<Color>,
    /// Selection background color.
    pub selection_color: Option<Color>,
    /// Cursor color.
    pub cursor_color: Option<Color>,
    /// Cursor width.
    pub cursor_width: f32,
    /// Font size.
    pub font_size: f32,
}

impl Default for TextInputTheme {
    fn default() -> Self {
        Self {
            height: 36.0,
            padding_horizontal: 12.0,
            padding_vertical: 8.0,
            corner_radius: 6.0,
            border_width: 1.0,
            background: None,
            border_color: None,
            focus_border_color: None,
            text_color: None,
            placeholder_color: None,
            selection_color: None,
            cursor_color: None,
            cursor_width: 2.0,
            font_size: 14.0,
        }
    }
}

/// Checkbox widget theme configuration.
#[derive(Debug, Clone)]
pub struct CheckboxTheme {
    /// Size of the checkbox box.
    pub size: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Border width when unchecked.
    pub border_width: f32,
    /// Gap between checkbox and label.
    pub label_gap: f32,
    /// Unchecked background color.
    pub unchecked_background: Option<Color>,
    /// Unchecked border color.
    pub unchecked_border: Option<Color>,
    /// Checked background color.
    pub checked_background: Option<Color>,
    /// Check mark color.
    pub check_color: Option<Color>,
    /// Hover background color.
    pub hover_background: Option<Color>,
    /// Label font size.
    pub font_size: f32,
}

impl Default for CheckboxTheme {
    fn default() -> Self {
        Self {
            size: 18.0,
            corner_radius: 4.0,
            border_width: 2.0,
            label_gap: 8.0,
            unchecked_background: None,
            unchecked_border: None,
            checked_background: None, // Uses theme.colors.primary
            check_color: None,        // Uses theme.colors.background
            hover_background: None,
            font_size: 14.0,
        }
    }
}

/// Slider widget theme configuration.
#[derive(Debug, Clone)]
pub struct SliderTheme {
    /// Track height.
    pub track_height: f32,
    /// Thumb diameter.
    pub thumb_size: f32,
    /// Track corner radius.
    pub track_radius: f32,
    /// Track background color (unfilled portion).
    pub track_background: Option<Color>,
    /// Track fill color (filled portion).
    pub track_fill: Option<Color>,
    /// Thumb color.
    pub thumb_color: Option<Color>,
    /// Thumb border color.
    pub thumb_border_color: Option<Color>,
    /// Thumb border width.
    pub thumb_border_width: f32,
    /// Thumb shadow softness.
    pub thumb_shadow: f32,
    /// Show value tooltip.
    pub show_tooltip: bool,
}

impl Default for SliderTheme {
    fn default() -> Self {
        Self {
            track_height: 4.0,
            thumb_size: 16.0,
            track_radius: 2.0,
            track_background: None,
            track_fill: None, // Uses theme.colors.primary
            thumb_color: None,
            thumb_border_color: None,
            thumb_border_width: 0.0,
            thumb_shadow: 4.0,
            show_tooltip: true,
        }
    }
}

/// Label widget theme configuration.
#[derive(Debug, Clone)]
pub struct LabelTheme {
    /// Default font size.
    pub font_size: f32,
    /// Heading font size (h1).
    pub heading_size: f32,
    /// Subheading font size (h2).
    pub subheading_size: f32,
    /// Small text font size.
    pub small_size: f32,
    /// Primary text color.
    pub color: Option<Color>,
    /// Secondary/muted text color.
    pub secondary_color: Option<Color>,
    /// Line height multiplier.
    pub line_height: f32,
}

impl Default for LabelTheme {
    fn default() -> Self {
        Self {
            font_size: 14.0,
            heading_size: 24.0,
            subheading_size: 18.0,
            small_size: 12.0,
            color: None,
            secondary_color: None,
            line_height: 1.5,
        }
    }
}

/// Panel/Card widget theme configuration.
#[derive(Debug, Clone)]
pub struct PanelTheme {
    /// Default padding.
    pub padding: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Border width.
    pub border_width: f32,
    /// Background color.
    pub background: Option<Color>,
    /// Border color.
    pub border_color: Option<Color>,
    /// Shadow softness (0 = no shadow).
    pub shadow: f32,
    /// Shadow color.
    pub shadow_color: Option<Color>,
    /// Glass blur amount (0 = no blur).
    pub glass_blur: f32,
}

impl Default for PanelTheme {
    fn default() -> Self {
        Self {
            padding: 16.0,
            corner_radius: 8.0,
            border_width: 1.0,
            background: None, // Uses theme.colors.surface
            border_color: None,
            shadow: 0.0,
            shadow_color: None,
            glass_blur: 0.0,
        }
    }
}

/// List widget theme configuration.
#[derive(Debug, Clone)]
pub struct ListTheme {
    /// Item height.
    pub item_height: f32,
    /// Item padding.
    pub item_padding: f32,
    /// Gap between items.
    pub gap: f32,
    /// Item corner radius.
    pub item_radius: f32,
    /// Item background on hover.
    pub hover_background: Option<Color>,
    /// Selected item background.
    pub selected_background: Option<Color>,
    /// Selected item text color.
    pub selected_text: Option<Color>,
    /// Stripe alternate rows.
    pub striped: bool,
    /// Stripe color.
    pub stripe_color: Option<Color>,
}

impl Default for ListTheme {
    fn default() -> Self {
        Self {
            item_height: 40.0,
            item_padding: 12.0,
            gap: 0.0,
            item_radius: 4.0,
            hover_background: None,
            selected_background: None,
            selected_text: None,
            striped: false,
            stripe_color: None,
        }
    }
}

/// ScrollView widget theme configuration.
#[derive(Debug, Clone)]
pub struct ScrollViewTheme {
    /// Scrollbar width.
    pub scrollbar_width: f32,
    /// Minimum scrollbar thumb height.
    pub min_thumb_height: f32,
    /// Scrollbar corner radius.
    pub scrollbar_radius: f32,
    /// Track color.
    pub track_color: Option<Color>,
    /// Thumb color.
    pub thumb_color: Option<Color>,
    /// Thumb color on hover.
    pub thumb_hover_color: Option<Color>,
    /// Auto-hide scrollbar when not scrolling.
    pub auto_hide: bool,
    /// Fade-out duration for auto-hide (seconds).
    pub fade_duration: f32,
}

impl Default for ScrollViewTheme {
    fn default() -> Self {
        Self {
            scrollbar_width: 8.0,
            min_thumb_height: 32.0,
            scrollbar_radius: 4.0,
            track_color: None,
            thumb_color: None,
            thumb_hover_color: None,
            auto_hide: true,
            fade_duration: 0.3,
        }
    }
}

/// The main theme trait.
///
/// Implement this to create custom themes. Widgets query the theme
/// for colors, spacing, and other styling properties.
///
/// # Widget-Specific Theming
///
/// Each widget type has its own configuration accessible via `button()`,
/// `text_input()`, etc. These return structs with `Option<Color>` fields
/// that, when `None`, fall back to the base theme colors.
pub trait Theme {
    /// Get theme colors.
    fn colors(&self) -> &ThemeColors;

    /// Get theme spacing.
    fn spacing(&self) -> &ThemeSpacing;

    /// Get theme border radii.
    fn radii(&self) -> &ThemeRadii;

    /// Get animation timing.
    fn animation(&self) -> &ThemeAnimation;

    /// Get focus ring configuration.
    fn focus_ring(&self) -> &FocusRingTheme;

    // =========================================================================
    // Widget-Specific Theme Accessors
    // =========================================================================

    /// Get button-specific theme configuration.
    fn button(&self) -> &ButtonTheme;

    /// Get text input-specific theme configuration.
    fn text_input(&self) -> &TextInputTheme;

    /// Get checkbox-specific theme configuration.
    fn checkbox(&self) -> &CheckboxTheme;

    /// Get slider-specific theme configuration.
    fn slider(&self) -> &SliderTheme;

    /// Get label-specific theme configuration.
    fn label(&self) -> &LabelTheme;

    /// Get panel-specific theme configuration.
    fn panel(&self) -> &PanelTheme;

    /// Get list-specific theme configuration.
    fn list(&self) -> &ListTheme;

    /// Get scroll view-specific theme configuration.
    fn scroll_view(&self) -> &ScrollViewTheme;

    // =========================================================================
    // Convenience Methods (with defaults)
    // =========================================================================

    /// Base font size in logical pixels.
    fn font_size(&self) -> f32 {
        14.0
    }

    /// Font size for headings.
    fn heading_size(&self) -> f32 {
        20.0
    }

    /// Font size for small text.
    fn small_size(&self) -> f32 {
        12.0
    }

    /// Default button height.
    fn button_height(&self) -> f32 {
        self.button().height
    }

    /// Default input height.
    fn input_height(&self) -> f32 {
        self.text_input().height
    }

    /// Focus ring width.
    fn focus_ring_width(&self) -> f32 {
        self.focus_ring().width
    }

    /// Focus ring offset from element.
    fn focus_ring_offset(&self) -> f32 {
        self.focus_ring().offset
    }
}

/// The default theme implementation.
///
/// Each field can be customized individually while leaving others at defaults:
///
/// ```ignore
/// use lumina_widgets::{DefaultTheme, ButtonTheme, ThemeColors};
/// use lumina::Color;
///
/// let theme = DefaultTheme {
///     colors: ThemeColors {
///         primary: Color::from_hex(0x7C3AED),  // Purple brand
///         ..Default::default()
///     },
///     button: ButtonTheme {
///         corner_radius: 20.0,  // Pill-shaped buttons
///         ..Default::default()
///     },
///     ..Default::default()
/// };
/// ```
#[derive(Debug, Clone, Default)]
pub struct DefaultTheme {
    /// Colors for this theme.
    pub colors: ThemeColors,
    /// Spacing values.
    pub spacing: ThemeSpacing,
    /// Border radii.
    pub radii: ThemeRadii,
    /// Animation timing.
    pub animation: ThemeAnimation,
    /// Focus ring configuration.
    pub focus_ring: FocusRingTheme,
    /// Button widget configuration.
    pub button: ButtonTheme,
    /// Text input widget configuration.
    pub text_input: TextInputTheme,
    /// Checkbox widget configuration.
    pub checkbox: CheckboxTheme,
    /// Slider widget configuration.
    pub slider: SliderTheme,
    /// Label widget configuration.
    pub label: LabelTheme,
    /// Panel widget configuration.
    pub panel: PanelTheme,
    /// List widget configuration.
    pub list: ListTheme,
    /// Scroll view widget configuration.
    pub scroll_view: ScrollViewTheme,
}

impl DefaultTheme {
    /// Create a new default theme.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a dark variant of the default theme.
    pub fn dark() -> Self {
        Self {
            colors: ThemeColors {
                primary: Color::from_hex(0x3B82F6),        // Brighter blue
                secondary: Color::from_hex(0x9CA3AF),      // Light gray
                background: Color::from_hex(0x111827),     // Dark blue-gray
                surface: Color::from_hex(0x1F2937),        // Slightly lighter
                text: Color::from_hex(0xF9FAFB),           // Near white
                text_secondary: Color::from_hex(0x9CA3AF), // Light gray
                disabled: Color::from_hex(0x4B5563),       // Medium gray
                error: Color::from_hex(0xEF4444),          // Bright red
                success: Color::from_hex(0x10B981),        // Bright green
                warning: Color::from_hex(0xF59E0B),        // Bright amber
                border: Color::from_hex(0x374151),         // Dark border
                focus_ring: Color::from_hex(0x60A5FA).with_alpha(0.5),
                hover_overlay: Color::WHITE.with_alpha(0.04),
                press_overlay: Color::WHITE.with_alpha(0.08),
            },
            ..Default::default()
        }
    }
}

impl Theme for DefaultTheme {
    fn colors(&self) -> &ThemeColors {
        &self.colors
    }

    fn spacing(&self) -> &ThemeSpacing {
        &self.spacing
    }

    fn radii(&self) -> &ThemeRadii {
        &self.radii
    }

    fn animation(&self) -> &ThemeAnimation {
        &self.animation
    }

    fn focus_ring(&self) -> &FocusRingTheme {
        &self.focus_ring
    }

    fn button(&self) -> &ButtonTheme {
        &self.button
    }

    fn text_input(&self) -> &TextInputTheme {
        &self.text_input
    }

    fn checkbox(&self) -> &CheckboxTheme {
        &self.checkbox
    }

    fn slider(&self) -> &SliderTheme {
        &self.slider
    }

    fn label(&self) -> &LabelTheme {
        &self.label
    }

    fn panel(&self) -> &PanelTheme {
        &self.panel
    }

    fn list(&self) -> &ListTheme {
        &self.list
    }

    fn scroll_view(&self) -> &ScrollViewTheme {
        &self.scroll_view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_colors_are_accessible() {
        let theme = DefaultTheme::new();

        // Primary text on background should have good contrast
        // (This is a simplified check - real contrast checking would use WCAG formulas)
        let text = theme.colors.text;
        let bg = theme.colors.background;

        // Compute relative luminance (simplified, colors are already linear)
        let text_lum = 0.2126 * text.r + 0.7152 * text.g + 0.0722 * text.b;
        let bg_lum = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b;

        // Text should be dark, background should be light (for light theme)
        assert!(text_lum < 0.2, "Text luminance {} should be < 0.2", text_lum);
        assert!(bg_lum > 0.8, "Background luminance {} should be > 0.8", bg_lum);
    }

    #[test]
    fn dark_theme_inverts_colors() {
        let light = DefaultTheme::new();
        let dark = DefaultTheme::dark();

        // Compute luminance for comparison
        let light_text_lum = 0.2126 * light.colors.text.r + 0.7152 * light.colors.text.g + 0.0722 * light.colors.text.b;
        let dark_text_lum = 0.2126 * dark.colors.text.r + 0.7152 * dark.colors.text.g + 0.0722 * dark.colors.text.b;
        let light_bg_lum = 0.2126 * light.colors.background.r + 0.7152 * light.colors.background.g + 0.0722 * light.colors.background.b;
        let dark_bg_lum = 0.2126 * dark.colors.background.r + 0.7152 * dark.colors.background.g + 0.0722 * dark.colors.background.b;

        // Text and background should be inverted
        assert!(light_text_lum < dark_text_lum, "Light text should be darker than dark theme text");
        assert!(light_bg_lum > dark_bg_lum, "Light background should be lighter than dark theme background");
    }
}
