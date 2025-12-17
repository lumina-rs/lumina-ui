# Lumina UI: Implementation Plan

## Executive Summary

This document outlines the complete architectural redesign of lumina-ui to achieve native-quality visual polish matching or exceeding platform-native toolkits. The plan leverages lumina's comprehensive GPU-accelerated effects system while maintaining the accessibility and internationalization focus that defines this project.

**Key Insight**: Lumina has evolved significantly since lumina-ui was instantiated. The crate now provides:
- Full event handling system with `ViewTree` dispatch
- Production-quality backdrop blur with vibrancy
- SDF edge distortion for organic/hand-painted effects
- Linear gradients with arbitrary angles
- Spring physics for natural animations
- HDR color support
- Material quality presets matching macOS

**The current lumina-ui architecture (Widget trait) is incompatible with lumina's View struct approach and must be redesigned.**

---

## Part 1: Architectural Redesign

### Current State (DEPRECATED)

```rust
// OLD: lumina-ui creates its own abstraction
pub trait Widget {
    fn update(&mut self, input: &InputState) -> WidgetResponse;
    fn render(&self, theme: &dyn Theme) -> WidgetRenderOutput;
    fn accessibility(&self) -> Option<AccessibilityAttrs>;
}
```

**Problems:**
1. Parallel abstraction to `lumina::View` creates confusion
2. Manual coordinate positioning required
3. Doesn't use lumina's event dispatch system
4. Doesn't leverage lumina's visual effects capabilities
5. State managed internally instead of via Signals

### New Architecture (TARGET)

```rust
// NEW: Widget functions that return lumina::View
pub fn button(label: &str) -> View {
    View::new()
        .role(Role::Button)
        .label(label)
        .style(button_style())
        .on_click(|_| { /* handler */ })
}

// NEW: Stateful widgets bind to Signals
pub fn checkbox(checked: &Signal<bool>, label: &str) -> View {
    let is_checked = checked.get();
    View::new()
        .role(Role::Checkbox)
        .label(label)
        .checked(is_checked)
        .style(checkbox_style(is_checked))
        .on_click({
            let checked = checked.clone();
            move |_| checked.set(!checked.get())
        })
}
```

### Layer Architecture

```
┌─────────────────────────────────────────────────────────────────────┐
│                        User Application                              │
│         fn my_ui(state: &AppState) -> View { ... }                  │
├─────────────────────────────────────────────────────────────────────┤
│                         lumina-ui                                    │
│   ┌─────────────┐  ┌─────────────┐  ┌─────────────┐                │
│   │   Widgets   │  │   Themes    │  │   Layouts   │                │
│   │  button()   │  │  Frosted    │  │  vstack()   │                │
│   │ checkbox()  │  │  Obsidian   │  │  hstack()   │                │
│   │  slider()   │  │  Material   │  │   grid()    │                │
│   │text_input() │  │   Custom    │  │  spacer()   │                │
│   └─────────────┘  └─────────────┘  └─────────────┘                │
├─────────────────────────────────────────────────────────────────────┤
│                           lumina                                     │
│   View · ViewTree · Style · Signal · Effect · QuadInstance          │
│   BackdropConfig · Spring · Color · AccessibilityAttrs              │
├─────────────────────────────────────────────────────────────────────┤
│                            wgpu                                      │
│                  Vulkan · Metal · DX12 · WebGPU                     │
└─────────────────────────────────────────────────────────────────────┘
```

---

## Part 2: Visual Effects

### 2.1 Materials & Glassmorphism

Lumina provides four production-quality material presets:

| Preset | Blur | Vibrancy | Brightness | Tint | Use Case |
|--------|------|----------|------------|------|----------|
| `frosted_glass()` | 20 | 1.8 | +0.05 | white 72% | Sheets, popovers |
| `vibrant_dark()` | 20 | 1.6 | -0.15 | dark 85% | Dark sidebars |
| `ultra_thin()` | 30 | 1.3 | 0.0 | white 40% | Menu bars |
| `thick()` | 40 | 1.5 | -0.05 | gray 90% | Sidebars |

**Implementation:**

```rust
// Panel with rounded glass effect - backdrop region corners must match View corners
// to avoid blur "leaking" outside the rounded panel shape
pub fn panel_glass() -> View {
    const RADIUS: f32 = 12.0;
    View::new()
        .backdrop_region(
            BackdropRegion::frosted_glass(0.0, 0.0, width, height)
                .with_corner_radius(RADIUS)  // Match the View's corner radius
        )
        .style(Style::new()
            .corner_radius(RADIUS)
            .border(1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.2)))
}

pub fn sidebar_dark() -> View {
    View::new()
        .backdrop_region(
            BackdropRegion::vibrant_dark(0.0, 0.0, width, height)
            // No corner radius needed - full height sidebar
        )
        .style(Style::new()
            .corner_radius(0.0))
}
```

**Note:** The `BackdropRegion` corner radii should match the View's `Style` corner radii to ensure the blur effect is properly clipped to the panel's rounded shape. Without matching radii, the blur would render as a rectangle with rounded View content on top, causing visual artifacts at the corners.

### 2.2 Shadows & Depth

Layered shadows create depth perception:

| Layer | Shadow Softness | Offset | Color | Use Case |
|-------|-----------------|--------|-------|----------|
| Raised | 8.0 | (0, 2) | black 10% | Buttons, cards |
| Floating | 16.0 | (0, 4) | black 15% | Dropdowns, popovers |
| Modal | 24.0 | (0, 8) | black 20% | Modals, sheets |
| Elevated | 32.0 | (0, 12) | black 25% | Context menus |

**Implementation:**

```rust
pub fn shadow_raised() -> Style {
    Style::new()
        .shadow_softness(8.0)
        .shadow_offset(0.0, 2.0)
        .shadow_color(Color::from_rgba(0.0, 0.0, 0.0, 0.10))
}

pub fn shadow_modal() -> Style {
    Style::new()
        .shadow_softness(24.0)
        .shadow_offset(0.0, 8.0)
        .shadow_color(Color::from_rgba(0.0, 0.0, 0.0, 0.20))
}
```

### 2.3 Gradients

Subtle gradients add depth and visual interest:

```rust
// Subtle top-light gradient for buttons
pub fn button_gradient_light() -> Style {
    Style::new()
        .gradient(
            Color::from_rgba(1.0, 1.0, 1.0, 0.15),  // Top: slightly lighter
            Color::from_rgba(0.0, 0.0, 0.0, 0.05),  // Bottom: slightly darker
        )
        .gradient_angle(std::f32::consts::FRAC_PI_2)  // Top to bottom
}

// Vibrant accent gradient
pub fn accent_gradient() -> Style {
    Style::new()
        .gradient(
            Color::from_hex(0x007AFF),  // Primary blue
            Color::from_hex(0x5856D6),  // Purple
        )
        .gradient_angle(std::f32::consts::FRAC_PI_4)  // 45 degrees
}
```

### 2.4 Corner Radii

Consistent corner radii create visual harmony:

| Element | Radius | Notes |
|---------|--------|-------|
| Small controls | 6px | Checkboxes, small buttons |
| Standard controls | 8px | Buttons, inputs |
| Cards | 12px | Panels, cards |
| Large containers | 16px | Modals, sheets |
| Extra large | 20px | Full-screen overlays |

**Per-corner control** for complex shapes:

```rust
// Segmented control: only outer corners rounded
Style::new().corner_radii(8.0, 0.0, 0.0, 8.0)  // TL, TR, BR, BL
```

### 2.5 SDF Edge Effects

For organic, hand-crafted feel:

```rust
// Subtle organic edge
pub fn organic_style() -> Style {
    Style::new()
        .distortion_strength(0.15)  // Subtle wobble
}

// Hand-painted look
pub fn sketchy_style() -> Style {
    Style::new()
        .distortion_strength(0.4)  // More pronounced wobble
}
```

### 2.6 Spring Animations

Critically-damped springs create responsive, natural animations:

| Animation | Stiffness | Damping | Duration | Use Case |
|-----------|-----------|---------|----------|----------|
| Snappy | 300 | 1.0 | ~200ms | Button press |
| Responsive | 200 | 1.0 | ~300ms | Focus changes |
| Smooth | 150 | 1.0 | ~400ms | Panel transitions |
| Bouncy | 200 | 0.7 | ~500ms | Playful elements |
| Gentle | 100 | 1.0 | ~600ms | Large panels |

**Implementation:**

```rust
pub struct SpringPresets;

impl SpringPresets {
    pub const SNAPPY: (f32, f32) = (300.0, 1.0);
    pub const RESPONSIVE: (f32, f32) = (200.0, 1.0);
    pub const SMOOTH: (f32, f32) = (150.0, 1.0);
    pub const BOUNCY: (f32, f32) = (200.0, 0.7);
    pub const GENTLE: (f32, f32) = (100.0, 1.0);
}
```

---

## Part 3: Theme System

### 3.1 Theme Trait

```rust
pub trait Theme: Send + Sync {
    // Color palette
    fn colors(&self) -> &ThemeColors;

    // Typography
    fn typography(&self) -> &ThemeTypography;

    // Spacing scale
    fn spacing(&self) -> &ThemeSpacing;

    // Corner radii
    fn radii(&self) -> &ThemeRadii;

    // Shadows
    fn shadows(&self) -> &ThemeShadows;

    // Animation parameters
    fn animation(&self) -> &ThemeAnimation;

    // Material/glass effects
    fn materials(&self) -> &ThemeMaterials;

    // Widget-specific configurations
    fn button(&self) -> &ButtonTheme;
    fn checkbox(&self) -> &CheckboxTheme;
    fn slider(&self) -> &SliderTheme;
    fn text_input(&self) -> &TextInputTheme;
    fn panel(&self) -> &PanelTheme;
    fn list(&self) -> &ListTheme;
    fn tooltip(&self) -> &TooltipTheme;
    fn modal(&self) -> &ModalTheme;
}
```

### 3.2 Color System

```rust
pub struct ThemeColors {
    // Backgrounds
    pub background: Color,           // App background
    pub surface: Color,              // Cards, panels
    pub surface_elevated: Color,     // Elevated surfaces

    // Content
    pub text_primary: Color,         // Primary text
    pub text_secondary: Color,       // Secondary text
    pub text_tertiary: Color,        // Placeholder text
    pub text_disabled: Color,        // Disabled text

    // Accent colors
    pub accent: Color,               // Primary accent
    pub accent_hover: Color,         // Accent on hover
    pub accent_pressed: Color,       // Accent when pressed

    // Semantic colors
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub info: Color,

    // Borders & dividers
    pub border: Color,
    pub border_focused: Color,
    pub divider: Color,

    // Focus
    pub focus_ring: Color,

    // Selection
    pub selection: Color,            // Text selection
    pub selection_inactive: Color,   // Unfocused selection
}
```

### 3.3 Demo Themes

#### Frosted Theme (Light)

```rust
pub struct FrostedTheme;

impl Theme for FrostedTheme {
    fn colors(&self) -> ThemeColors {
        ThemeColors {
            background: Color::from_hex(0xFFFFFF),
            surface: Color::from_hex(0xF5F5F7),
            surface_elevated: Color::from_hex(0xFFFFFF),

            text_primary: Color::from_hex(0x1D1D1F),
            text_secondary: Color::from_hex(0x86868B),
            text_tertiary: Color::from_hex(0xAEAEB2),
            text_disabled: Color::from_hex(0xC7C7CC),

            accent: Color::from_hex(0x007AFF),  // Primary blue
            accent_hover: Color::from_hex(0x0066CC),
            accent_pressed: Color::from_hex(0x004C99),

            success: Color::from_hex(0x34C759),  // Green
            warning: Color::from_hex(0xFF9500),  // Orange
            error: Color::from_hex(0xFF3B30),    // Red
            info: Color::from_hex(0x5AC8FA),     // Teal

            border: Color::from_rgba(0.0, 0.0, 0.0, 0.1),
            border_focused: Color::from_hex(0x007AFF),
            divider: Color::from_rgba(0.0, 0.0, 0.0, 0.1),

            focus_ring: Color::from_rgba(0.0, 0.48, 1.0, 0.4),

            selection: Color::from_rgba(0.0, 0.48, 1.0, 0.3),
            selection_inactive: Color::from_rgba(0.0, 0.0, 0.0, 0.1),
        }
    }

    fn materials(&self) -> ThemeMaterials {
        ThemeMaterials {
            panel: BackdropConfig::frosted_glass(),
            sidebar: BackdropConfig::thick(),
            popover: BackdropConfig::ultra_thin(),
            modal: BackdropConfig::frosted_glass(),
        }
    }

    // ... other implementations
}
```

#### Obsidian Theme (Dark)

```rust
pub struct ObsidianTheme;

impl Theme for ObsidianTheme {
    fn colors(&self) -> ThemeColors {
        ThemeColors {
            background: Color::from_hex(0x000000),
            surface: Color::from_hex(0x1C1C1E),
            surface_elevated: Color::from_hex(0x2C2C2E),

            text_primary: Color::from_hex(0xFFFFFF),
            text_secondary: Color::from_hex(0x98989D),
            text_tertiary: Color::from_hex(0x636366),
            text_disabled: Color::from_hex(0x48484A),

            accent: Color::from_hex(0x0A84FF),  // Primary blue (elevated for dark)
            accent_hover: Color::from_hex(0x409CFF),
            accent_pressed: Color::from_hex(0x0066CC),

            success: Color::from_hex(0x30D158),  // Green (elevated)
            warning: Color::from_hex(0xFF9F0A),  // Orange (elevated)
            error: Color::from_hex(0xFF453A),    // Red (elevated)
            info: Color::from_hex(0x64D2FF),     // Teal (elevated)

            border: Color::from_rgba(1.0, 1.0, 1.0, 0.1),
            border_focused: Color::from_hex(0x0A84FF),
            divider: Color::from_rgba(1.0, 1.0, 1.0, 0.1),

            focus_ring: Color::from_rgba(0.04, 0.52, 1.0, 0.5),

            selection: Color::from_rgba(0.04, 0.52, 1.0, 0.4),
            selection_inactive: Color::from_rgba(1.0, 1.0, 1.0, 0.1),
        }
    }

    fn materials(&self) -> ThemeMaterials {
        ThemeMaterials {
            panel: BackdropConfig::vibrant_dark(),
            sidebar: BackdropConfig::vibrant_dark()
                .with_brightness(-0.2),
            popover: BackdropConfig::vibrant_dark()
                .with_blur_radius(25.0),
            modal: BackdropConfig::vibrant_dark(),
        }
    }

    // ... other implementations
}
```

#### Material Design Theme

```rust
pub struct MaterialTheme {
    primary: Color,
    on_primary: Color,
    secondary: Color,
    dark_mode: bool,
}

impl MaterialTheme {
    pub fn light(primary: Color) -> Self {
        Self {
            primary,
            on_primary: Color::WHITE,
            secondary: /* compute from primary */,
            dark_mode: false,
        }
    }

    pub fn dark(primary: Color) -> Self {
        Self {
            primary,
            on_primary: Color::BLACK,
            secondary: /* compute from primary */,
            dark_mode: true,
        }
    }
}
```

#### High Contrast Theme (Accessibility)

```rust
pub struct HighContrastTheme {
    inverted: bool,  // True for white-on-black
}

impl Theme for HighContrastTheme {
    fn colors(&self) -> ThemeColors {
        if self.inverted {
            ThemeColors {
                background: Color::BLACK,
                text_primary: Color::WHITE,
                accent: Color::from_hex(0xFFFF00),  // Yellow for maximum contrast
                border: Color::WHITE,
                // High contrast borders and focus indicators
                focus_ring: Color::from_hex(0xFFFF00),
                // ... all colors maximized for contrast
            }
        } else {
            ThemeColors {
                background: Color::WHITE,
                text_primary: Color::BLACK,
                accent: Color::from_hex(0x0000FF),  // Pure blue
                border: Color::BLACK,
                focus_ring: Color::from_hex(0x0000FF),
                // ...
            }
        }
    }

    fn materials(&self) -> ThemeMaterials {
        // No blur/glass effects in high contrast mode
        ThemeMaterials::solid_fallback()
    }
}
```

---

## Part 4: Performance Profiles

### 4.1 Profile Definitions

| Profile | Target Device | Blur Algorithm | Quality | Frame Budget |
|---------|---------------|----------------|---------|--------------|
| `Ultra` | Pro workstations | Gaussian | Maximum | <4ms |
| `Quality` | Dedicated GPU | Kawase 6-iter | High | <8ms |
| `Balanced` | Integrated GPU | Kawase 4-iter | Good | <12ms |
| `Performance` | Embedded/Mobile | Kawase 2-iter | Acceptable | <16ms |
| `Minimal` | Low-end | DualFilter | Basic | <20ms |

### 4.2 Profile Configuration

```rust
pub enum PerformanceProfile {
    Ultra,
    Quality,
    Balanced,
    Performance,
    Minimal,
}

impl PerformanceProfile {
    pub fn backdrop_config(&self) -> BackdropConfig {
        match self {
            Self::Ultra => BackdropConfig::new()
                .algorithm(BlurAlgorithm::Gaussian { passes: 2 })
                .downsample_factor(1.0)
                .linear_space(true),

            Self::Quality => BackdropConfig::new()
                .algorithm(BlurAlgorithm::Kawase { iterations: 6 })
                .downsample_factor(0.75)
                .linear_space(true),

            Self::Balanced => BackdropConfig::new()
                .algorithm(BlurAlgorithm::Kawase { iterations: 4 })
                .downsample_factor(0.5)
                .linear_space(true),

            Self::Performance => BackdropConfig::new()
                .algorithm(BlurAlgorithm::Kawase { iterations: 2 })
                .downsample_factor(0.5)
                .linear_space(false),

            Self::Minimal => BackdropConfig::new()
                .algorithm(BlurAlgorithm::DualFilter { iterations: 2 })
                .downsample_factor(0.25)
                .linear_space(false),
        }
    }

    pub fn shadow_enabled(&self) -> bool {
        !matches!(self, Self::Minimal)
    }

    pub fn animation_enabled(&self) -> bool {
        !matches!(self, Self::Minimal)
    }

    pub fn gradient_enabled(&self) -> bool {
        !matches!(self, Self::Minimal | Self::Performance)
    }
}
```

### 4.3 Adaptive Quality

```rust
pub struct AdaptiveQuality {
    target_fps: f32,
    current_profile: PerformanceProfile,
    frame_times: RingBuffer<f32, 60>,
}

impl AdaptiveQuality {
    pub fn update(&mut self, frame_time: f32) {
        self.frame_times.push(frame_time);

        let avg = self.frame_times.average();
        let target_time = 1.0 / self.target_fps;

        if avg > target_time * 1.2 {
            // Downgrade quality
            self.current_profile = self.current_profile.lower();
        } else if avg < target_time * 0.7 {
            // Upgrade quality
            self.current_profile = self.current_profile.higher();
        }
    }
}
```

---

## Part 5: Demo System

### 5.1 Demo Application Architecture

```rust
pub struct DemoApp {
    // Theme selection
    current_theme: Box<dyn Theme>,
    theme_name: String,

    // Performance profile
    profile: PerformanceProfile,

    // Demo state
    demo_state: DemoState,

    // Golden image capture
    capture_mode: bool,
}

pub struct DemoState {
    // Widget states for demo
    checkbox_checked: Signal<bool>,
    slider_value: Signal<f32>,
    text_input_value: Signal<String>,
    selected_tab: Signal<usize>,
    list_selection: Signal<Option<usize>>,

    // Animation demos
    spring_demo_position: Spring2D,
    tween_demo_progress: f32,
}
```

### 5.2 Demo Scenes

#### Widget Showcase

```rust
fn widget_showcase(state: &DemoState, theme: &dyn Theme) -> View {
    vstack([
        // Header
        label("Widget Showcase")
            .font_size(28.0)
            .font_weight(FontWeight::Bold),

        spacer(16.0),

        // Buttons section
        section("Buttons", [
            hstack([
                button("Primary").style(ButtonStyle::Primary),
                button("Secondary").style(ButtonStyle::Secondary),
                button("Ghost").style(ButtonStyle::Ghost),
                button("Danger").style(ButtonStyle::Danger),
            ]).spacing(8.0),

            hstack([
                button("Disabled").disabled(true),
                button("Loading").loading(true),
            ]).spacing(8.0),
        ]),

        // Inputs section
        section("Inputs", [
            text_input(&state.text_input_value)
                .placeholder("Enter text..."),

            text_input(&Signal::new("".into()))
                .placeholder("Password")
                .password(true),

            hstack([
                label("Volume"),
                slider(&state.slider_value, 0.0..=100.0),
                label(format!("{:.0}%", state.slider_value.get())),
            ]).spacing(8.0),
        ]),

        // Toggles section
        section("Toggles", [
            checkbox(&state.checkbox_checked, "Enable notifications"),
            checkbox(&Signal::new(true), "Already enabled"),
            checkbox(&Signal::new(false), "Disabled option").disabled(true),
        ]),

        // Lists section
        section("Lists", [
            list(&["Option 1", "Option 2", "Option 3", "Option 4"])
                .selection(&state.list_selection)
                .height(150.0),
        ]),
    ])
    .spacing(24.0)
    .padding(32.0)
}
```

#### Glass Effects Showcase

```rust
fn glass_showcase(theme: &dyn Theme) -> View {
    // Vibrant background
    zstack([
        // Background gradient
        gradient_background([
            Color::from_hex(0xFF6B6B),
            Color::from_hex(0x4ECDC4),
            Color::from_hex(0x45B7D1),
        ]),

        // Glass panels
        vstack([
            panel_glass("Frosted Glass")
                .backdrop(BackdropConfig::frosted_glass()),

            panel_glass("Vibrant Dark")
                .backdrop(BackdropConfig::vibrant_dark()),

            panel_glass("Ultra Thin")
                .backdrop(BackdropConfig::ultra_thin()),

            panel_glass("Thick Material")
                .backdrop(BackdropConfig::thick()),
        ])
        .spacing(16.0)
        .padding(32.0),
    ])
}
```

#### Animation Showcase

```rust
fn animation_showcase(state: &mut DemoState) -> View {
    vstack([
        section("Spring Physics", [
            // Interactive spring demo
            spring_demo(&mut state.spring_demo_position),

            // Spring presets comparison
            hstack([
                spring_box("Snappy", SpringPresets::SNAPPY),
                spring_box("Bouncy", SpringPresets::BOUNCY),
                spring_box("Gentle", SpringPresets::GENTLE),
            ]).spacing(16.0),
        ]),

        section("Press Animations", [
            hstack([
                button("Click Me").spring_press(true),
                button("Scale").scale_on_press(0.95),
                button("No Animation").spring_press(false),
            ]).spacing(8.0),
        ]),

        section("Hover Effects", [
            hstack([
                hover_card("Lift").hover_lift(4.0),
                hover_card("Glow").hover_glow(true),
                hover_card("Scale").hover_scale(1.02),
            ]).spacing(16.0),
        ]),
    ])
    .spacing(24.0)
    .padding(32.0)
}
```

### 5.3 Theme Switcher

```rust
fn theme_switcher(current: &str, on_change: impl Fn(&str)) -> View {
    hstack([
        theme_button("Frosted", "frosted", current, &on_change),
        theme_button("Obsidian", "obsidian", current, &on_change),
        theme_button("Material", "material", current, &on_change),
        theme_button("High Contrast", "high_contrast", current, &on_change),
    ])
    .spacing(8.0)
}

fn theme_button(
    label: &str,
    id: &str,
    current: &str,
    on_change: &impl Fn(&str),
) -> View {
    button(label)
        .style(if current == id {
            ButtonStyle::Primary
        } else {
            ButtonStyle::Secondary
        })
        .on_click(move |_| on_change(id))
}
```

### 5.4 Performance Profile Selector

```rust
fn profile_selector(current: PerformanceProfile) -> View {
    vstack([
        label("Performance Profile"),

        hstack([
            profile_chip("Ultra", PerformanceProfile::Ultra, current),
            profile_chip("Quality", PerformanceProfile::Quality, current),
            profile_chip("Balanced", PerformanceProfile::Balanced, current),
            profile_chip("Performance", PerformanceProfile::Performance, current),
            profile_chip("Minimal", PerformanceProfile::Minimal, current),
        ]).spacing(4.0),

        // Live metrics
        hstack([
            metric("Frame Time", format!("{:.1}ms", frame_time)),
            metric("FPS", format!("{:.0}", fps)),
            metric("GPU Usage", format!("{:.0}%", gpu_usage)),
        ]).spacing(16.0),
    ])
    .spacing(8.0)
}
```

---

## Part 6: Golden Image Testing

### 6.1 Test Infrastructure

```rust
pub struct GoldenImageTest {
    name: String,
    theme: Box<dyn Theme>,
    profile: PerformanceProfile,
    size: (u32, u32),
    scene: Box<dyn Fn() -> View>,
}

impl GoldenImageTest {
    pub fn run(&self) -> TestResult {
        // 1. Render scene to texture
        let rendered = self.render_to_texture();

        // 2. Load golden image
        let golden_path = format!(
            "golden/{}_{}_{}.png",
            self.name,
            self.theme_name(),
            self.profile_name()
        );

        // 3. Compare with threshold
        let diff = image_diff(&rendered, &golden_path);

        if diff > THRESHOLD {
            // Save diff image for debugging
            save_diff_image(&rendered, &golden_path, &diff_path);
            TestResult::Fail { diff, diff_path }
        } else {
            TestResult::Pass
        }
    }

    pub fn update_golden(&self) {
        let rendered = self.render_to_texture();
        let path = self.golden_path();
        rendered.save(&path);
    }
}
```

### 6.2 Golden Image Matrix

Generate golden images for each combination:

| Scene | Frosted | Obsidian | Material | High Contrast |
|-------|-------------|------------|----------|---------------|
| Widget Showcase | ✓ | ✓ | ✓ | ✓ |
| Glass Effects | ✓ | ✓ | ✓ | N/A |
| Typography | ✓ | ✓ | ✓ | ✓ |
| Animations (static) | ✓ | ✓ | ✓ | ✓ |
| Form Example | ✓ | ✓ | ✓ | ✓ |
| List Example | ✓ | ✓ | ✓ | ✓ |

**Per Performance Profile:**

| Scene | Ultra | Quality | Balanced | Performance | Minimal |
|-------|-------|---------|----------|-------------|---------|
| Glass Effects | ✓ | ✓ | ✓ | ✓ | ✓ |
| Shadows | ✓ | ✓ | ✓ | ✓ | disabled |
| Gradients | ✓ | ✓ | ✓ | disabled | disabled |

### 6.3 Test Execution

```rust
#[test]
fn golden_widget_showcase_frosted() {
    GoldenImageTest::new("widget_showcase")
        .theme(FrostedTheme)
        .profile(PerformanceProfile::Quality)
        .size(1280, 720)
        .scene(|| widget_showcase(&DemoState::default()))
        .run()
        .assert_pass();
}

#[test]
fn golden_glass_effects_all_profiles() {
    for profile in PerformanceProfile::all() {
        GoldenImageTest::new("glass_effects")
            .theme(ObsidianTheme)
            .profile(profile)
            .size(1280, 720)
            .scene(|| glass_showcase())
            .run()
            .assert_pass();
    }
}
```

### 6.4 CI Integration

```yaml
# .github/workflows/golden.yml
name: Golden Image Tests

on: [push, pull_request]

jobs:
  golden:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install dependencies
        run: |
          sudo apt-get update
          sudo apt-get install -y libvulkan1 mesa-vulkan-drivers

      - name: Run golden image tests
        run: cargo test --features golden-tests

      - name: Upload diff images on failure
        if: failure()
        uses: actions/upload-artifact@v4
        with:
          name: golden-diffs
          path: target/golden-diffs/
```

---

## Part 7: Implementation Phases

### Current Status (Updated 2025-12-16)

#### Completed

- [x] **Architecture:** View-based button widget (`button()` -> View)
- [x] **Architecture:** Button variants (Primary, Secondary, Ghost, Danger)
- [x] **Architecture:** Button state management (hovered, pressed, focused, disabled)
- [x] **Architecture:** Focus ring implementation via child View
- [x] **Architecture:** `ButtonTextInfo` for render layer text extraction
- [x] **Architecture:** Layout helpers: `vstack()`, `hstack()`, `zstack()`, `spacer()`, `divider()`
- [x] **Theme:** FrostedTheme (light mode, Apple HIG colors)
- [x] **Theme:** `frosted_palette` color constants exported
- [x] **Testing:** Golden image test infrastructure (`tests/golden/`)
- [x] **Testing:** `WidgetTestHarness` bridging Views → ViewTree → QuadInstances → headless rendering
- [x] **Testing:** 12 golden images for button widget and layouts
- [x] **Testing:** CI workflow (`.github/workflows/golden.yml`)

#### Architecture Validated

```rust
// Widget functions return Views
let btn = button("Save")
    .variant(ButtonVariant::Primary)
    .hovered(is_hovered)
    .focused(is_focused)
    .build();

// Layout helpers compose Views
let ui = vstack([
    hstack([button("Cancel").build(), spacer(), button("Save").build()]).gap(8.0),
    divider(),
]).padding(16.0);

// Text info for separate text rendering
let text_info = button("Label").text_info();
```

#### Golden Image Test Coverage

| Scene | Dimensions | Status |
|-------|------------|--------|
| button_primary | 400×200 | ✅ |
| button_secondary | 400×200 | ✅ |
| button_ghost | 400×200 | ✅ |
| button_danger | 400×200 | ✅ |
| button_variants | 600×200 | ✅ |
| button_states | 600×200 | ✅ |
| button_focused | 400×200 | ✅ |
| button_disabled | 600×200 | ✅ |
| button_danger_focused | 400×200 | ✅ |
| layout_vstack | 400×300 | ✅ |
| layout_hstack_spacer | 600×200 | ✅ |
| layout_form | 600×200 | ✅ |

---

### Phase 1: Golden Image Testing Infrastructure (COMPLETED)

**Goal:** Establish visual regression testing early to catch issues as we build.

**Rationale:** Getting testing infrastructure first means:
- Every new widget/theme is tested immediately
- We catch visual regressions as we build
- No retrofitting tests later
- CI catches issues before merge

1. ~~Create golden image test infrastructure (`tests/golden/`)~~ ✅
2. ~~Implement headless rendering to texture~~ ✅ (via lumina's `HeadlessContext`)
3. ~~Implement image diff algorithm with threshold~~ ✅ (via lumina's `GoldenTest`)
4. ~~Generate initial golden images for button widget~~ ✅ (12 images)
5. ~~Set up CI pipeline for golden tests~~ ✅ (`.github/workflows/golden.yml`)
6. ~~Document golden image update process (`GOLDEN_UPDATE=1`)~~ ✅
7. Create test matrix: themes × profiles × widgets (partial - Frosted theme only)

**Running Tests:**
```bash
# Run golden tests
cargo test --features golden-tests --test golden_tests

# Update golden images after visual changes
GOLDEN_UPDATE=1 cargo test --features golden-tests --test golden_tests
```

### Phase 2: Demo Application (COMPLETED)

**Goal:** Build a demo app that validates the architecture end-to-end.

**Rationale:** A working demo proves the architecture before adding more widgets.

**Status (2025-12-16):**
- [x] Demo app scaffold (`examples/demo_app.rs`)
- [x] ViewTree integration for layout
- [x] Button rendering with hover states
- [x] Focus state tracking with Signals
- [x] Keyboard navigation (Tab, arrows, Enter/Space)
- [x] Hit testing for mouse interaction
- [x] Frame metrics (FPS, frame time)
- [x] Text rendering via Frame API
- [x] **Text-aware layout via `compute_layout_with_text()`**

**Completed Integration:**

Button widget now uses Lumina's text API:
```rust
// Button with embedded text content
let btn = button("Save")
    .variant(ButtonVariant::Primary)
    .build();
// Text is automatically measured, centered, and positioned
```

Label helper for text views:
```rust
// Simple text with styling
let title = label("Hello World")
    .font_size(24.0)
    .color(palette::TEXT_PRIMARY)
    .build();
```

Demo app uses text-aware layout:
```rust
let mut tree = ViewTree::new(view);
tree.compute_layout_with_text(width, height, &mut text_renderer)?;
let (quads, positioned_text) = tree.generate_render_data();
```

### Phase 3: ObsidianTheme (Dark Mode)

**Goal:** Validate theme system with a second complete theme.

**Rationale:** Dark mode tests theming properly before adding more widgets.

1. Implement `ObsidianTheme` with dark mode colors
2. Create `obsidian_palette` color constants
3. Update button to support theme parameter
4. Add theme-aware focus ring colors
5. Generate golden images for Obsidian theme
6. Test theme switching in demo app

### Phase 4: Remaining Widgets

**Goal:** Implement all core widgets using the validated architecture.

**Rationale:** By now we have testing, demo app, and two themes - signatures are stable.

1. `checkbox(signal, label)` with spring animations
2. `slider(signal, min, max)` with thumb spring physics
3. `text_input(signal)` with full IME support
4. `panel()` with glassmorphism support
5. `scroll_view()` with momentum scrolling
6. `list(items)` with virtualization
7. `tooltip(content)` with delay and positioning

### Phase 5: Visual Effects Integration

**Goal:** Connect widgets to lumina's full visual effects system.

1. Integrate backdrop blur with panels (`BackdropConfig`)
2. Implement shadow presets (raised, floating, modal, elevated)
3. Add gradient support to buttons
4. Implement spring animations for all interactions
5. Add hover lift/glow effects
6. Implement smooth focus ring transitions

### Phase 6: Additional Themes & Profiles

**Goal:** Complete theme and performance profile coverage.

1. Implement `MaterialTheme` (Material Design 3)
2. Implement `HighContrastTheme` (WCAG AAA)
3. Implement performance profiles (Ultra, Quality, Balanced, Performance, Minimal)
4. Add adaptive quality system
5. Generate complete golden image matrix

### Phase 7: Polish & Documentation

**Goal:** Production readiness.

1. Performance optimization pass
2. Accessibility audit and fixes
3. IME testing with real input methods
4. Complete API documentation
5. Create tutorial and examples
6. Write migration guide from Widget trait

---

## Part 8: File Structure

```
lumina-ui/
├── src/
│   ├── lib.rs                    # Crate root
│   │
│   ├── widgets/                  # Widget functions
│   │   ├── mod.rs
│   │   ├── button.rs             # button() -> View
│   │   ├── checkbox.rs           # checkbox() -> View
│   │   ├── slider.rs             # slider() -> View
│   │   ├── text_input.rs         # text_input() -> View
│   │   ├── label.rs              # label() -> View
│   │   ├── panel.rs              # panel() -> View
│   │   ├── list.rs               # list() -> View
│   │   ├── scroll_view.rs        # scroll_view() -> View
│   │   ├── tooltip.rs            # tooltip() -> View
│   │   └── modal.rs              # modal() -> View
│   │
│   ├── layout/                   # Layout helpers
│   │   ├── mod.rs
│   │   ├── stack.rs              # vstack(), hstack(), zstack()
│   │   ├── grid.rs               # grid()
│   │   └── spacer.rs             # spacer(), divider()
│   │
│   ├── theme/                    # Theme system
│   │   ├── mod.rs                # Theme trait
│   │   ├── colors.rs             # ThemeColors
│   │   ├── typography.rs         # ThemeTypography
│   │   ├── spacing.rs            # ThemeSpacing
│   │   ├── shadows.rs            # ThemeShadows
│   │   ├── materials.rs          # ThemeMaterials
│   │   ├── frosted.rs            # FrostedTheme (light)
│   │   ├── obsidian.rs           # ObsidianTheme (dark)
│   │   ├── material.rs           # MaterialTheme
│   │   └── high_contrast.rs      # HighContrastTheme
│   │
│   ├── animation/                # Animation utilities
│   │   ├── mod.rs
│   │   ├── spring.rs             # Spring presets
│   │   └── transitions.rs        # View transitions
│   │
│   ├── profile/                  # Performance profiles
│   │   ├── mod.rs
│   │   └── adaptive.rs           # Adaptive quality
│   │
│   └── prelude.rs                # Convenient imports
│
├── examples/
│   ├── demo_app.rs               # Full demo application
│   ├── widget_showcase.rs        # Widget examples
│   ├── glass_effects.rs          # Glass/blur demo
│   ├── theme_comparison.rs       # Theme side-by-side
│   └── performance_test.rs       # Benchmark app
│
├── tests/
│   ├── golden/                   # Golden image tests
│   │   ├── mod.rs
│   │   └── images/               # Reference images
│   │       ├── widget_showcase_apple_light_quality.png
│   │       ├── widget_showcase_apple_dark_quality.png
│   │       ├── glass_effects_apple_dark_ultra.png
│   │       └── ...
│   │
│   └── integration/              # Integration tests
│       ├── widget_tests.rs
│       └── theme_tests.rs
│
├── docs/
│   ├── APPLE_QUALITY_IMPLEMENTATION_PLAN.md  # This document
│   ├── THEME_GUIDE.md            # Theme customization guide
│   ├── MIGRATION.md              # Migration from old API
│   └── GOLDEN_IMAGES.md          # Golden image workflow
│
└── golden/                       # Golden reference images
    ├── widget_showcase/
    ├── glass_effects/
    ├── typography/
    └── animations/
```

---

## Part 9: Success Criteria

### Visual Quality

- [ ] Glass effects indistinguishable from macOS at first glance
- [ ] Shadows look natural with proper depth perception
- [ ] Typography renders crisp at all DPI scales
- [ ] Animations feel responsive and natural (no jank)
- [ ] Focus states clearly visible but not jarring

### Performance

- [ ] 120fps on modern hardware with Quality profile
- [ ] 60fps on integrated GPU with Balanced profile
- [ ] <16ms frame time on embedded with Performance profile
- [ ] No frame drops during spring animations
- [ ] Memory usage stable (no leaks over time)

### Accessibility

- [ ] All widgets work with VoiceOver (macOS)
- [ ] All widgets work with NVDA (Windows)
- [ ] All widgets work with Orca (Linux)
- [ ] High contrast theme passes WCAG AAA
- [ ] Reduced motion respected for all animations

### Developer Experience

- [ ] Widget functions are self-documenting
- [ ] Theme customization is intuitive
- [ ] Error messages are helpful
- [ ] Examples cover common use cases
- [ ] Migration from old API is straightforward

### Testing

- [ ] Golden images for all theme/profile combinations
- [ ] CI catches visual regressions
- [ ] <5 second test execution time
- [ ] False positive rate <1%

---

## Appendix A: Lumina API Reference

### QuadInstance Fields (Visual Effects)

```rust
QuadInstance {
    position: [f32; 2],           // Top-left corner
    size: [f32; 2],               // Width, height
    color: [f32; 4],              // Background RGBA
    radii: [f32; 4],              // Corner radii [TL, TR, BR, BL]
    border_width: f32,            // Border thickness
    border_color: [f32; 4],       // Border RGBA
    shadow_softness: f32,         // Blur radius
    shadow_color: [f32; 4],       // Shadow RGBA
    shadow_offset: [f32; 2],      // Shadow displacement
    gradient_start: [f32; 4],     // Gradient start color
    gradient_end: [f32; 4],       // Gradient end color
    gradient_params: [f32; 4],    // [angle, enabled, _, _]
    transform_style: [f32; 4],    // [skew, rotation, texture_mix, distortion]
    texture_params: [f32; 4],     // [texture_id, tile_x, tile_y, _]
}
```

### BackdropConfig Fields (Glass Effects)

```rust
BackdropConfig {
    blur_radius: f32,             // 0-50+
    algorithm: BlurAlgorithm,     // Gaussian, Kawase, DualFilter
    downsample_factor: f32,       // 0.125-1.0
    vibrancy: f32,                // 0-2.0
    brightness: f32,              // -1.0 to 1.0
    tint: [f32; 4],               // RGBA
    noise_intensity: f32,         // 0-0.15
    noise_stable: bool,           // Temporal stability
    linear_space: bool,           // Linear color blending
    layer: u32,                   // Backdrop layer
    reduced_transparency: bool,   // Accessibility
    solid_fallback_color: [f32; 4],
}
```

### BackdropRegion (Positioned Glass Effects)

```rust
BackdropRegion {
    rect: [f32; 4],               // [x, y, width, height] in logical pixels
    corner_radii: [f32; 4],       // [TL, TR, BR, BL] in logical pixels
    config: BackdropConfig,       // Effect configuration
}

// Constructors
BackdropRegion::new(x, y, w, h, config)              // Sharp corners
BackdropRegion::new_rounded(x, y, w, h, radii, cfg)  // Per-corner radii
BackdropRegion::frosted_glass(x, y, w, h)            // Preset
BackdropRegion::vibrant_dark(x, y, w, h)             // Preset

// Builder methods
.with_corner_radius(radius: f32)        // Uniform radius
.with_corner_radii(radii: [f32; 4])     // Per-corner radii

// Query
.has_rounded_corners() -> bool
```

### Spring Configuration

```rust
// Typical values
stiffness: 100-300  // Higher = faster
damping: 0.7-1.0    // 1.0 = critically damped, <1.0 = bouncy
```

---

## Appendix B: Color Tokens

### Frosted Palette (Light Mode)

| Token | Hex | RGB | Use |
|-------|-----|-----|-----|
| System Blue | #007AFF | 0, 122, 255 | Primary accent |
| System Green | #34C759 | 52, 199, 89 | Success |
| System Orange | #FF9500 | 255, 149, 0 | Warning |
| System Red | #FF3B30 | 255, 59, 48 | Error |
| System Teal | #5AC8FA | 90, 200, 250 | Info |
| Label | #1D1D1F | 29, 29, 31 | Primary text |
| Secondary Label | #86868B | 134, 134, 139 | Secondary text |
| Tertiary Label | #AEAEB2 | 174, 174, 178 | Placeholder |
| Separator | #C6C6C8 | 198, 198, 200 | Dividers |
| Background | #FFFFFF | 255, 255, 255 | App background |
| Secondary Background | #F2F2F7 | 242, 242, 247 | Grouped |

### Obsidian Palette (Dark Mode)

| Token | Hex | RGB | Use |
|-------|-----|-----|-----|
| System Blue | #0A84FF | 10, 132, 255 | Primary accent |
| System Green | #30D158 | 48, 209, 88 | Success |
| System Orange | #FF9F0A | 255, 159, 10 | Warning |
| System Red | #FF453A | 255, 69, 58 | Error |
| System Teal | #64D2FF | 100, 210, 255 | Info |
| Label | #FFFFFF | 255, 255, 255 | Primary text |
| Secondary Label | #98989D | 152, 152, 157 | Secondary text |
| Tertiary Label | #636366 | 99, 99, 102 | Placeholder |
| Separator | #38383A | 56, 56, 58 | Dividers |
| Background | #000000 | 0, 0, 0 | App background |
| Secondary Background | #1C1C1E | 28, 28, 30 | Grouped |

---

*Document Version: 1.2*
*Last Updated: 2025-12-16*
*Author: Claude (Opus 4.5)*

---

## Changelog

### v1.3 (2025-12-16)
- **Phase 2 Progress:** Demo app scaffold complete with interactive buttons
- Demo app features: ViewTree layout, hover/focus states, keyboard nav, hit testing, FPS metrics
- Lumina updated with `Frame` builder API for composable rendering (quads + text)
- Next: Integrate text rendering using `renderer.frame().quads().text().present()`

### v1.2 (2025-12-16)
- Added `BackdropRegion` API reference section documenting rounded corner support
- Updated `panel_glass()` example to use `BackdropRegion` with matching corner radii
- Added note explaining importance of matching View and BackdropRegion corner radii
- Reflects lumina commit b6e0cfa: SDF-based corner masking for backdrop blur

### v1.1 (2024-12-16)
- Updated with current implementation status
- Reordered phases: Golden Image Testing -> Demo App -> Dark Mode -> Widgets
- Rationale: Test early, validate architecture before adding widgets
- Removed time estimates per project guidelines
