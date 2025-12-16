# Lumina UI Theme Specification

This document provides exact specifications for implementing production-quality themes in lumina-ui.

## Theme Architecture

```rust
/// The complete theme interface for lumina-ui widgets.
pub trait Theme: Send + Sync {
    /// Color palette for the theme
    fn colors(&self) -> &ThemeColors;

    /// Typography settings
    fn typography(&self) -> &ThemeTypography;

    /// Spacing scale (4px base unit)
    fn spacing(&self) -> &ThemeSpacing;

    /// Corner radius presets
    fn radii(&self) -> &ThemeRadii;

    /// Shadow configurations
    fn shadows(&self) -> &ThemeShadows;

    /// Animation parameters
    fn animation(&self) -> &ThemeAnimation;

    /// Material/glass effect configurations
    fn materials(&self) -> &ThemeMaterials;

    /// Button-specific styling
    fn button(&self) -> ButtonTheme;

    /// Checkbox-specific styling
    fn checkbox(&self) -> CheckboxTheme;

    /// Slider-specific styling
    fn slider(&self) -> SliderTheme;

    /// Text input styling
    fn text_input(&self) -> TextInputTheme;

    /// Panel/card styling
    fn panel(&self) -> PanelTheme;

    /// List styling
    fn list(&self) -> ListTheme;

    /// Tooltip styling
    fn tooltip(&self) -> TooltipTheme;

    /// Modal/dialog styling
    fn modal(&self) -> ModalTheme;

    /// Scrollbar styling
    fn scrollbar(&self) -> ScrollbarTheme;

    /// Whether this is a dark theme
    fn is_dark(&self) -> bool;

    /// Name for debugging/display
    fn name(&self) -> &'static str;
}
```

---

## Color System

### ThemeColors Structure

```rust
pub struct ThemeColors {
    // ═══════════════════════════════════════════════════════════════
    // BACKGROUNDS
    // ═══════════════════════════════════════════════════════════════

    /// Primary app background
    pub background: Color,

    /// Secondary background for grouped content
    pub background_secondary: Color,

    /// Tertiary background for nested groups
    pub background_tertiary: Color,

    /// Surface color for cards and panels
    pub surface: Color,

    /// Elevated surface (popovers, dropdowns)
    pub surface_elevated: Color,

    // ═══════════════════════════════════════════════════════════════
    // TEXT
    // ═══════════════════════════════════════════════════════════════

    /// Primary text color (labels, headings)
    pub text_primary: Color,

    /// Secondary text color (descriptions, hints)
    pub text_secondary: Color,

    /// Tertiary text color (placeholders)
    pub text_tertiary: Color,

    /// Disabled text color
    pub text_disabled: Color,

    /// Text on accent backgrounds
    pub text_on_accent: Color,

    // ═══════════════════════════════════════════════════════════════
    // ACCENT COLORS
    // ═══════════════════════════════════════════════════════════════

    /// Primary accent color (buttons, links, selections)
    pub accent: Color,

    /// Accent color on hover
    pub accent_hover: Color,

    /// Accent color when pressed
    pub accent_pressed: Color,

    /// Subtle accent for backgrounds
    pub accent_subtle: Color,

    // ═══════════════════════════════════════════════════════════════
    // SEMANTIC COLORS
    // ═══════════════════════════════════════════════════════════════

    /// Success state
    pub success: Color,
    pub success_subtle: Color,

    /// Warning state
    pub warning: Color,
    pub warning_subtle: Color,

    /// Error/danger state
    pub error: Color,
    pub error_subtle: Color,

    /// Informational state
    pub info: Color,
    pub info_subtle: Color,

    // ═══════════════════════════════════════════════════════════════
    // BORDERS & DIVIDERS
    // ═══════════════════════════════════════════════════════════════

    /// Default border color
    pub border: Color,

    /// Border color for focused elements
    pub border_focused: Color,

    /// Border color for hovered elements
    pub border_hover: Color,

    /// Divider/separator color
    pub divider: Color,

    // ═══════════════════════════════════════════════════════════════
    // INTERACTIVE STATES
    // ═══════════════════════════════════════════════════════════════

    /// Focus ring color (with alpha)
    pub focus_ring: Color,

    /// Text selection background
    pub selection: Color,

    /// Text selection when window unfocused
    pub selection_inactive: Color,

    /// Hover overlay color
    pub hover_overlay: Color,

    /// Press overlay color
    pub press_overlay: Color,
}
```

---

## Frosted Theme (Light Mode)

### Color Values

```rust
impl ThemeColors {
    pub fn frosted() -> Self {
        Self {
            // Backgrounds
            background: Color::from_hex(0xFFFFFF),
            background_secondary: Color::from_hex(0xF2F2F7),
            background_tertiary: Color::from_hex(0xFFFFFF),
            surface: Color::from_hex(0xFFFFFF),
            surface_elevated: Color::from_hex(0xFFFFFF),

            // Text
            text_primary: Color::from_rgba_u8(29, 29, 31, 255),     // #1D1D1F
            text_secondary: Color::from_rgba_u8(134, 134, 139, 255), // #86868B
            text_tertiary: Color::from_rgba_u8(174, 174, 178, 255),  // #AEAEB2
            text_disabled: Color::from_rgba_u8(199, 199, 204, 255),  // #C7C7CC
            text_on_accent: Color::WHITE,

            // Accent
            accent: Color::from_hex(0x007AFF),           // Primary blue
            accent_hover: Color::from_hex(0x0066CC),
            accent_pressed: Color::from_hex(0x004C99),
            accent_subtle: Color::from_rgba(0.0, 0.48, 1.0, 0.1),

            // Semantic
            success: Color::from_hex(0x34C759),          // Green
            success_subtle: Color::from_rgba(0.20, 0.78, 0.35, 0.15),
            warning: Color::from_hex(0xFF9500),          // Orange
            warning_subtle: Color::from_rgba(1.0, 0.58, 0.0, 0.15),
            error: Color::from_hex(0xFF3B30),            // Red
            error_subtle: Color::from_rgba(1.0, 0.23, 0.19, 0.15),
            info: Color::from_hex(0x5AC8FA),             // Teal
            info_subtle: Color::from_rgba(0.35, 0.78, 0.98, 0.15),

            // Borders
            border: Color::from_rgba(0.0, 0.0, 0.0, 0.1),
            border_focused: Color::from_hex(0x007AFF),
            border_hover: Color::from_rgba(0.0, 0.0, 0.0, 0.15),
            divider: Color::from_rgba_u8(198, 198, 200, 255), // #C6C6C8

            // Interactive
            focus_ring: Color::from_rgba(0.0, 0.48, 1.0, 0.4),
            selection: Color::from_rgba(0.0, 0.48, 1.0, 0.25),
            selection_inactive: Color::from_rgba(0.0, 0.0, 0.0, 0.1),
            hover_overlay: Color::from_rgba(0.0, 0.0, 0.0, 0.04),
            press_overlay: Color::from_rgba(0.0, 0.0, 0.0, 0.08),
        }
    }
}
```

### Typography

```rust
impl ThemeTypography {
    pub fn system() -> Self {
        Self {
            // Font families (system fonts)
            font_family: "system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif",
            font_family_mono: "'SF Mono', Menlo, monospace",

            // Font sizes (in points, converted to pixels by multiplying by 1.333)
            size_xs: 11.0,      // Caption 2
            size_sm: 12.0,      // Caption 1
            size_base: 13.0,    // Body (macOS), Subheadline
            size_md: 15.0,      // Body (iOS)
            size_lg: 17.0,      // Headline
            size_xl: 20.0,      // Title 3
            size_2xl: 22.0,     // Title 2
            size_3xl: 28.0,     // Title 1
            size_4xl: 34.0,     // Large Title

            // Font weights
            weight_regular: 400,
            weight_medium: 500,
            weight_semibold: 600,
            weight_bold: 700,

            // Line heights (relative to font size)
            line_height_tight: 1.2,
            line_height_normal: 1.4,
            line_height_relaxed: 1.6,

            // Letter spacing
            tracking_tight: -0.02,
            tracking_normal: 0.0,
            tracking_wide: 0.02,
        }
    }
}
```

### Materials

```rust
impl ThemeMaterials {
    pub fn frosted() -> Self {
        Self {
            // Standard panel glass
            panel: BackdropConfig {
                blur_radius: 20.0,
                algorithm: BlurAlgorithm::Kawase { iterations: 4 },
                downsample_factor: 0.5,
                vibrancy: 1.8,
                brightness: 0.05,
                tint: [1.0, 1.0, 1.0, 0.72],
                noise_intensity: 0.025,
                noise_stable: true,
                linear_space: true,
                ..Default::default()
            },

            // Sidebar material
            sidebar: BackdropConfig {
                blur_radius: 40.0,
                algorithm: BlurAlgorithm::Kawase { iterations: 4 },
                downsample_factor: 0.5,
                vibrancy: 1.5,
                brightness: -0.05,
                tint: [0.9, 0.9, 0.92, 0.9],
                noise_intensity: 0.035,
                noise_stable: true,
                linear_space: true,
                ..Default::default()
            },

            // Menu/popover material
            popover: BackdropConfig {
                blur_radius: 30.0,
                algorithm: BlurAlgorithm::Kawase { iterations: 4 },
                downsample_factor: 0.5,
                vibrancy: 1.3,
                brightness: 0.0,
                tint: [1.0, 1.0, 1.0, 0.4],
                noise_intensity: 0.02,
                noise_stable: true,
                linear_space: true,
                ..Default::default()
            },

            // Modal background
            modal_backdrop: BackdropConfig {
                blur_radius: 20.0,
                algorithm: BlurAlgorithm::Kawase { iterations: 4 },
                downsample_factor: 0.5,
                vibrancy: 1.8,
                brightness: 0.05,
                tint: [1.0, 1.0, 1.0, 0.72],
                noise_intensity: 0.025,
                noise_stable: true,
                linear_space: true,
                ..Default::default()
            },

            // Scrim behind modals
            scrim_color: Color::from_rgba(0.0, 0.0, 0.0, 0.3),
        }
    }
}
```

---

## Obsidian Theme (Dark Mode)

### Color Values

```rust
impl ThemeColors {
    pub fn obsidian() -> Self {
        Self {
            // Backgrounds
            background: Color::from_hex(0x000000),
            background_secondary: Color::from_hex(0x1C1C1E),
            background_tertiary: Color::from_hex(0x2C2C2E),
            surface: Color::from_hex(0x1C1C1E),
            surface_elevated: Color::from_hex(0x2C2C2E),

            // Text
            text_primary: Color::WHITE,
            text_secondary: Color::from_rgba_u8(152, 152, 157, 255), // #98989D
            text_tertiary: Color::from_rgba_u8(99, 99, 102, 255),    // #636366
            text_disabled: Color::from_rgba_u8(72, 72, 74, 255),     // #48484A
            text_on_accent: Color::WHITE,

            // Accent (elevated brightness for dark mode)
            accent: Color::from_hex(0x0A84FF),           // Primary blue (elevated)
            accent_hover: Color::from_hex(0x409CFF),
            accent_pressed: Color::from_hex(0x0066CC),
            accent_subtle: Color::from_rgba(0.04, 0.52, 1.0, 0.2),

            // Semantic (elevated brightness for dark mode)
            success: Color::from_hex(0x30D158),          // Green (elevated)
            success_subtle: Color::from_rgba(0.19, 0.82, 0.35, 0.2),
            warning: Color::from_hex(0xFF9F0A),          // Orange (elevated)
            warning_subtle: Color::from_rgba(1.0, 0.62, 0.04, 0.2),
            error: Color::from_hex(0xFF453A),            // Red (elevated)
            error_subtle: Color::from_rgba(1.0, 0.27, 0.23, 0.2),
            info: Color::from_hex(0x64D2FF),             // Teal (elevated)
            info_subtle: Color::from_rgba(0.39, 0.82, 1.0, 0.2),

            // Borders
            border: Color::from_rgba(1.0, 1.0, 1.0, 0.1),
            border_focused: Color::from_hex(0x0A84FF),
            border_hover: Color::from_rgba(1.0, 1.0, 1.0, 0.15),
            divider: Color::from_rgba_u8(56, 56, 58, 255), // #38383A

            // Interactive
            focus_ring: Color::from_rgba(0.04, 0.52, 1.0, 0.5),
            selection: Color::from_rgba(0.04, 0.52, 1.0, 0.35),
            selection_inactive: Color::from_rgba(1.0, 1.0, 1.0, 0.1),
            hover_overlay: Color::from_rgba(1.0, 1.0, 1.0, 0.05),
            press_overlay: Color::from_rgba(1.0, 1.0, 1.0, 0.1),
        }
    }
}
```

### Materials

```rust
impl ThemeMaterials {
    pub fn obsidian() -> Self {
        Self {
            // Standard panel glass (dark variant)
            panel: BackdropConfig {
                blur_radius: 20.0,
                algorithm: BlurAlgorithm::Kawase { iterations: 4 },
                downsample_factor: 0.5,
                vibrancy: 1.6,
                brightness: -0.15,
                tint: [0.15, 0.15, 0.15, 0.85],
                noise_intensity: 0.03,
                noise_stable: true,
                linear_space: true,
                ..Default::default()
            },

            // Sidebar material (dark)
            sidebar: BackdropConfig {
                blur_radius: 40.0,
                algorithm: BlurAlgorithm::Kawase { iterations: 4 },
                downsample_factor: 0.5,
                vibrancy: 1.4,
                brightness: -0.2,
                tint: [0.1, 0.1, 0.1, 0.9],
                noise_intensity: 0.035,
                noise_stable: true,
                linear_space: true,
                ..Default::default()
            },

            // Menu/popover material (dark)
            popover: BackdropConfig {
                blur_radius: 25.0,
                algorithm: BlurAlgorithm::Kawase { iterations: 4 },
                downsample_factor: 0.5,
                vibrancy: 1.5,
                brightness: -0.1,
                tint: [0.2, 0.2, 0.2, 0.8],
                noise_intensity: 0.025,
                noise_stable: true,
                linear_space: true,
                ..Default::default()
            },

            // Modal background (dark)
            modal_backdrop: BackdropConfig {
                blur_radius: 20.0,
                algorithm: BlurAlgorithm::Kawase { iterations: 4 },
                downsample_factor: 0.5,
                vibrancy: 1.6,
                brightness: -0.15,
                tint: [0.15, 0.15, 0.15, 0.85],
                noise_intensity: 0.03,
                noise_stable: true,
                linear_space: true,
                ..Default::default()
            },

            // Scrim behind modals (darker for dark theme)
            scrim_color: Color::from_rgba(0.0, 0.0, 0.0, 0.5),
        }
    }
}
```

---

## High Contrast Theme

For accessibility compliance, with maximum contrast ratios.

```rust
impl ThemeColors {
    pub fn high_contrast_dark() -> Self {
        Self {
            // Pure black/white backgrounds
            background: Color::BLACK,
            background_secondary: Color::BLACK,
            background_tertiary: Color::BLACK,
            surface: Color::BLACK,
            surface_elevated: Color::from_hex(0x1A1A1A),

            // Pure white text
            text_primary: Color::WHITE,
            text_secondary: Color::WHITE,
            text_tertiary: Color::from_rgba(1.0, 1.0, 1.0, 0.8),
            text_disabled: Color::from_rgba(1.0, 1.0, 1.0, 0.5),
            text_on_accent: Color::BLACK,

            // High-visibility accent (yellow for maximum contrast)
            accent: Color::from_hex(0xFFFF00),           // Yellow
            accent_hover: Color::from_hex(0xFFFF66),
            accent_pressed: Color::from_hex(0xCCCC00),
            accent_subtle: Color::from_rgba(1.0, 1.0, 0.0, 0.3),

            // Semantic colors (high visibility variants)
            success: Color::from_hex(0x00FF00),          // Pure green
            success_subtle: Color::from_rgba(0.0, 1.0, 0.0, 0.3),
            warning: Color::from_hex(0xFFAA00),          // Orange
            warning_subtle: Color::from_rgba(1.0, 0.67, 0.0, 0.3),
            error: Color::from_hex(0xFF0000),            // Pure red
            error_subtle: Color::from_rgba(1.0, 0.0, 0.0, 0.3),
            info: Color::from_hex(0x00FFFF),             // Cyan
            info_subtle: Color::from_rgba(0.0, 1.0, 1.0, 0.3),

            // High contrast borders
            border: Color::WHITE,
            border_focused: Color::from_hex(0xFFFF00),
            border_hover: Color::WHITE,
            divider: Color::WHITE,

            // High visibility focus
            focus_ring: Color::from_hex(0xFFFF00),
            selection: Color::from_rgba(1.0, 1.0, 0.0, 0.5),
            selection_inactive: Color::from_rgba(1.0, 1.0, 1.0, 0.3),
            hover_overlay: Color::from_rgba(1.0, 1.0, 1.0, 0.1),
            press_overlay: Color::from_rgba(1.0, 1.0, 1.0, 0.2),
        }
    }
}

impl ThemeMaterials {
    pub fn high_contrast() -> Self {
        Self {
            // No blur effects in high contrast mode
            panel: BackdropConfig::solid_fallback(Color::BLACK),
            sidebar: BackdropConfig::solid_fallback(Color::BLACK),
            popover: BackdropConfig::solid_fallback(Color::from_hex(0x1A1A1A)),
            modal_backdrop: BackdropConfig::solid_fallback(Color::BLACK),
            scrim_color: Color::from_rgba(0.0, 0.0, 0.0, 0.8),
        }
    }
}
```

---

## Spacing System

Based on a 4px grid system.

```rust
pub struct ThemeSpacing {
    /// Base unit (4px)
    pub unit: f32,

    /// Extra small (4px) - tight padding
    pub xs: f32,

    /// Small (8px) - standard internal padding
    pub sm: f32,

    /// Medium (12px) - between related elements
    pub md: f32,

    /// Large (16px) - between sections
    pub lg: f32,

    /// Extra large (24px) - major sections
    pub xl: f32,

    /// 2XL (32px) - page margins
    pub xxl: f32,

    /// 3XL (48px) - large gaps
    pub xxxl: f32,
}

impl ThemeSpacing {
    pub fn default() -> Self {
        Self {
            unit: 4.0,
            xs: 4.0,
            sm: 8.0,
            md: 12.0,
            lg: 16.0,
            xl: 24.0,
            xxl: 32.0,
            xxxl: 48.0,
        }
    }
}
```

---

## Corner Radii

```rust
pub struct ThemeRadii {
    /// No radius (0px)
    pub none: f32,

    /// Extra small (4px) - small badges
    pub xs: f32,

    /// Small (6px) - checkboxes, small controls
    pub sm: f32,

    /// Medium (8px) - buttons, inputs
    pub md: f32,

    /// Large (12px) - cards, panels
    pub lg: f32,

    /// Extra large (16px) - modals
    pub xl: f32,

    /// 2XL (20px) - large dialogs
    pub xxl: f32,

    /// Full (9999px) - pills, circles
    pub full: f32,
}

impl ThemeRadii {
    pub fn default() -> Self {
        Self {
            none: 0.0,
            xs: 4.0,
            sm: 6.0,
            md: 8.0,
            lg: 12.0,
            xl: 16.0,
            xxl: 20.0,
            full: 9999.0,
        }
    }
}
```

---

## Shadow System

```rust
pub struct ThemeShadows {
    /// Subtle shadow for raised elements
    pub raised: ShadowConfig,

    /// Standard shadow for floating elements
    pub floating: ShadowConfig,

    /// Prominent shadow for modals
    pub modal: ShadowConfig,

    /// Deep shadow for elevated content
    pub elevated: ShadowConfig,
}

pub struct ShadowConfig {
    pub softness: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub color: Color,
}

impl ThemeShadows {
    pub fn light() -> Self {
        Self {
            raised: ShadowConfig {
                softness: 8.0,
                offset_x: 0.0,
                offset_y: 2.0,
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.10),
            },
            floating: ShadowConfig {
                softness: 16.0,
                offset_x: 0.0,
                offset_y: 4.0,
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.15),
            },
            modal: ShadowConfig {
                softness: 24.0,
                offset_x: 0.0,
                offset_y: 8.0,
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.20),
            },
            elevated: ShadowConfig {
                softness: 32.0,
                offset_x: 0.0,
                offset_y: 12.0,
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.25),
            },
        }
    }

    pub fn dark() -> Self {
        // Darker shadows for dark theme
        Self {
            raised: ShadowConfig {
                softness: 8.0,
                offset_x: 0.0,
                offset_y: 2.0,
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.30),
            },
            floating: ShadowConfig {
                softness: 16.0,
                offset_x: 0.0,
                offset_y: 4.0,
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.40),
            },
            modal: ShadowConfig {
                softness: 24.0,
                offset_x: 0.0,
                offset_y: 8.0,
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.50),
            },
            elevated: ShadowConfig {
                softness: 32.0,
                offset_x: 0.0,
                offset_y: 12.0,
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.60),
            },
        }
    }
}
```

---

## Animation Parameters

```rust
pub struct ThemeAnimation {
    /// Spring presets
    pub spring: SpringPresets,

    /// Duration presets (milliseconds)
    pub durations: DurationPresets,

    /// Whether animations are enabled
    pub enabled: bool,

    /// Reduced motion mode
    pub reduced_motion: bool,
}

pub struct SpringPresets {
    /// Very fast (press feedback)
    pub snappy: (f32, f32),    // (stiffness, damping)

    /// Fast (focus changes)
    pub responsive: (f32, f32),

    /// Standard (most transitions)
    pub smooth: (f32, f32),

    /// Playful (enter animations)
    pub bouncy: (f32, f32),

    /// Slow (large elements)
    pub gentle: (f32, f32),
}

impl SpringPresets {
    pub fn default() -> Self {
        Self {
            snappy: (300.0, 1.0),      // ~200ms
            responsive: (200.0, 1.0),  // ~300ms
            smooth: (150.0, 1.0),      // ~400ms
            bouncy: (200.0, 0.7),      // ~500ms with overshoot
            gentle: (100.0, 1.0),      // ~600ms
        }
    }
}

pub struct DurationPresets {
    /// Instant feedback (50ms)
    pub instant: f32,

    /// Fast transition (100ms)
    pub fast: f32,

    /// Normal transition (200ms)
    pub normal: f32,

    /// Slow transition (300ms)
    pub slow: f32,

    /// Very slow (500ms)
    pub very_slow: f32,
}

impl DurationPresets {
    pub fn default() -> Self {
        Self {
            instant: 50.0,
            fast: 100.0,
            normal: 200.0,
            slow: 300.0,
            very_slow: 500.0,
        }
    }
}
```

---

## Widget-Specific Themes

### Button Theme

```rust
pub struct ButtonTheme {
    // Sizing
    pub height: f32,
    pub min_width: f32,
    pub padding_x: f32,
    pub padding_y: f32,
    pub icon_size: f32,
    pub icon_gap: f32,

    // Typography
    pub font_size: f32,
    pub font_weight: u32,

    // Visuals
    pub corner_radius: f32,
    pub border_width: f32,

    // Primary variant colors
    pub primary_bg: Color,
    pub primary_bg_hover: Color,
    pub primary_bg_pressed: Color,
    pub primary_text: Color,

    // Secondary variant colors
    pub secondary_bg: Color,
    pub secondary_bg_hover: Color,
    pub secondary_bg_pressed: Color,
    pub secondary_text: Color,
    pub secondary_border: Color,

    // Ghost variant colors
    pub ghost_bg: Color,
    pub ghost_bg_hover: Color,
    pub ghost_bg_pressed: Color,
    pub ghost_text: Color,

    // Danger variant colors
    pub danger_bg: Color,
    pub danger_bg_hover: Color,
    pub danger_bg_pressed: Color,
    pub danger_text: Color,

    // Disabled state
    pub disabled_bg: Color,
    pub disabled_text: Color,

    // Animation
    pub press_scale: f32,  // Scale factor when pressed (0.95-0.98)
}

impl ButtonTheme {
    pub fn from_colors(colors: &ThemeColors) -> Self {
        Self {
            height: 28.0,
            min_width: 64.0,
            padding_x: 12.0,
            padding_y: 4.0,
            icon_size: 16.0,
            icon_gap: 6.0,

            font_size: 13.0,
            font_weight: 500,

            corner_radius: 6.0,
            border_width: 1.0,

            primary_bg: colors.accent,
            primary_bg_hover: colors.accent_hover,
            primary_bg_pressed: colors.accent_pressed,
            primary_text: colors.text_on_accent,

            secondary_bg: Color::TRANSPARENT,
            secondary_bg_hover: colors.hover_overlay,
            secondary_bg_pressed: colors.press_overlay,
            secondary_text: colors.accent,
            secondary_border: colors.border,

            ghost_bg: Color::TRANSPARENT,
            ghost_bg_hover: colors.hover_overlay,
            ghost_bg_pressed: colors.press_overlay,
            ghost_text: colors.text_primary,

            danger_bg: colors.error,
            danger_bg_hover: Color::from_hex(0xE6342B),
            danger_bg_pressed: Color::from_hex(0xCC2E26),
            danger_text: Color::WHITE,

            disabled_bg: Color::from_rgba(0.0, 0.0, 0.0, 0.05),
            disabled_text: colors.text_disabled,

            press_scale: 0.97,
        }
    }
}
```

### Checkbox Theme

```rust
pub struct CheckboxTheme {
    // Sizing
    pub box_size: f32,
    pub label_gap: f32,

    // Typography
    pub font_size: f32,

    // Visuals
    pub corner_radius: f32,
    pub border_width: f32,
    pub check_stroke_width: f32,

    // Colors
    pub unchecked_bg: Color,
    pub unchecked_border: Color,
    pub checked_bg: Color,
    pub checked_border: Color,
    pub check_color: Color,
    pub hover_border: Color,
    pub disabled_bg: Color,
    pub disabled_border: Color,
    pub label_color: Color,
    pub label_disabled: Color,

    // Animation
    pub check_animation_duration: f32,
}

impl CheckboxTheme {
    pub fn from_colors(colors: &ThemeColors) -> Self {
        Self {
            box_size: 14.0,
            label_gap: 8.0,

            font_size: 13.0,

            corner_radius: 4.0,
            border_width: 1.0,
            check_stroke_width: 2.0,

            unchecked_bg: Color::WHITE,
            unchecked_border: colors.border,
            checked_bg: colors.accent,
            checked_border: colors.accent,
            check_color: Color::WHITE,
            hover_border: colors.border_hover,
            disabled_bg: colors.background_secondary,
            disabled_border: Color::from_rgba(0.0, 0.0, 0.0, 0.05),
            label_color: colors.text_primary,
            label_disabled: colors.text_disabled,

            check_animation_duration: 150.0,
        }
    }
}
```

### Text Input Theme

```rust
pub struct TextInputTheme {
    // Sizing
    pub height: f32,
    pub padding_x: f32,
    pub padding_y: f32,

    // Typography
    pub font_size: f32,
    pub placeholder_size: f32,

    // Visuals
    pub corner_radius: f32,
    pub border_width: f32,

    // Colors
    pub bg: Color,
    pub bg_hover: Color,
    pub bg_focused: Color,
    pub bg_disabled: Color,
    pub border: Color,
    pub border_hover: Color,
    pub border_focused: Color,
    pub border_error: Color,
    pub text: Color,
    pub text_disabled: Color,
    pub placeholder: Color,
    pub selection: Color,

    // Cursor
    pub cursor_color: Color,
    pub cursor_width: f32,
    pub cursor_blink_rate: f32,  // ms

    // IME
    pub ime_underline_color: Color,
    pub ime_underline_width: f32,
}

impl TextInputTheme {
    pub fn from_colors(colors: &ThemeColors) -> Self {
        Self {
            height: 22.0,
            padding_x: 8.0,
            padding_y: 2.0,

            font_size: 13.0,
            placeholder_size: 13.0,

            corner_radius: 4.0,
            border_width: 1.0,

            bg: Color::WHITE,
            bg_hover: Color::WHITE,
            bg_focused: Color::WHITE,
            bg_disabled: colors.background_secondary,
            border: colors.border,
            border_hover: colors.border_hover,
            border_focused: colors.accent,
            border_error: colors.error,
            text: colors.text_primary,
            text_disabled: colors.text_disabled,
            placeholder: colors.text_tertiary,
            selection: colors.selection,

            cursor_color: colors.text_primary,
            cursor_width: 1.0,
            cursor_blink_rate: 500.0,

            ime_underline_color: colors.text_primary,
            ime_underline_width: 1.0,
        }
    }
}
```

---

## Performance Profile Overrides

Each performance profile can override theme values:

```rust
impl Theme {
    pub fn with_profile(self, profile: PerformanceProfile) -> ProfiledTheme {
        let mut materials = self.materials().clone();

        match profile {
            PerformanceProfile::Ultra => {
                // Maximum quality
                materials.apply_quality(BackdropQuality::Ultra);
            }
            PerformanceProfile::Quality => {
                // High quality
                materials.apply_quality(BackdropQuality::Quality);
            }
            PerformanceProfile::Balanced => {
                // Default quality
                materials.apply_quality(BackdropQuality::Balanced);
            }
            PerformanceProfile::Performance => {
                // Reduced quality
                materials.apply_quality(BackdropQuality::Performance);
                // Disable gradients
            }
            PerformanceProfile::Minimal => {
                // Solid fallbacks only
                materials = ThemeMaterials::solid_fallbacks(&self.colors());
                // Disable shadows
                // Disable animations
            }
        }

        ProfiledTheme {
            base: self,
            materials,
            profile,
        }
    }
}
```

---

*Document Version: 1.0*
*Last Updated: 2024-12-16*
