# Golden Image Testing for Lumina UI

This document describes the visual regression testing system for lumina-ui using golden images.

## Overview

Golden image testing ensures that visual changes to the UI are intentional and reviewed. Each test renders a scene to a texture and compares it against a pre-approved "golden" reference image.

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        Test Runner                               │
│                     (cargo test --features golden)               │
├─────────────────────────────────────────────────────────────────┤
│                                                                  │
│  ┌─────────────┐    ┌─────────────┐    ┌─────────────┐         │
│  │   Scene     │───▶│  Renderer   │───▶│  Comparator │         │
│  │  Generator  │    │  (Headless) │    │             │         │
│  └─────────────┘    └─────────────┘    └─────────────┘         │
│                            │                  │                  │
│                            ▼                  ▼                  │
│                    ┌─────────────┐    ┌─────────────┐          │
│                    │  Rendered   │    │   Golden    │          │
│                    │   Image     │    │   Image     │          │
│                    └─────────────┘    └─────────────┘          │
│                            │                  │                  │
│                            └────────┬─────────┘                  │
│                                     ▼                            │
│                            ┌─────────────┐                      │
│                            │    Diff     │                      │
│                            │  Analysis   │                      │
│                            └─────────────┘                      │
│                                     │                            │
│                          ┌──────────┴──────────┐                │
│                          ▼                     ▼                 │
│                    ┌──────────┐          ┌──────────┐           │
│                    │   PASS   │          │   FAIL   │           │
│                    │ (< 0.1%) │          │ (> 0.1%) │           │
│                    └──────────┘          └──────────┘           │
│                                                │                 │
│                                                ▼                 │
│                                         ┌──────────┐            │
│                                         │   Diff   │            │
│                                         │  Image   │            │
│                                         └──────────┘            │
│                                                                  │
└─────────────────────────────────────────────────────────────────┘
```

## Test Matrix

### Themes x Scenes

| Scene | Frosted | Obsidian | Material | High Contrast |
|-------|:-----------:|:----------:|:--------:|:-------------:|
| Widget Showcase | ✓ | ✓ | ✓ | ✓ |
| Button States | ✓ | ✓ | ✓ | ✓ |
| Form Controls | ✓ | ✓ | ✓ | ✓ |
| Glass Effects | ✓ | ✓ | ✓ | N/A |
| Typography | ✓ | ✓ | ✓ | ✓ |
| List & Selection | ✓ | ✓ | ✓ | ✓ |
| Shadows & Depth | ✓ | ✓ | ✓ | N/A |
| Focus States | ✓ | ✓ | ✓ | ✓ |
| Disabled States | ✓ | ✓ | ✓ | ✓ |

### Performance Profiles x Glass Effects

| Profile | Gaussian | Kawase | DualFilter | Notes |
|---------|:--------:|:------:|:----------:|-------|
| Ultra | ✓ | - | - | 2-pass Gaussian |
| Quality | - | ✓ (6) | - | 6 iterations |
| Balanced | - | ✓ (4) | - | 4 iterations |
| Performance | - | ✓ (2) | - | 2 iterations |
| Minimal | - | - | ✓ (2) | Fallback |

**Total Images:** ~60 golden images

## Implementation

### Test Infrastructure

```rust
// tests/golden/mod.rs

use lumina::{Compositor, RenderTarget};
use lumina_ui::{Theme, PerformanceProfile};
use image::{ImageBuffer, Rgba};

/// Configuration for a golden image test
pub struct GoldenTest {
    /// Unique name for this test
    pub name: &'static str,

    /// Theme to use for rendering
    pub theme: Box<dyn Theme>,

    /// Performance profile
    pub profile: PerformanceProfile,

    /// Output dimensions
    pub width: u32,
    pub height: u32,

    /// Scene builder function
    pub scene: fn() -> lumina::View,

    /// Pixel difference threshold (0.0 - 1.0)
    pub threshold: f32,
}

impl GoldenTest {
    /// Run the golden image test
    pub fn run(&self) -> TestResult {
        // 1. Render scene to texture
        let rendered = self.render();

        // 2. Load golden image
        let golden_path = self.golden_path();

        match self.load_golden(&golden_path) {
            Ok(golden) => {
                // 3. Compare images
                let diff = compare_images(&rendered, &golden);

                if diff.percentage > self.threshold {
                    // Save diff image for inspection
                    let diff_path = self.diff_path();
                    save_diff_image(&rendered, &golden, &diff_path);

                    TestResult::Fail {
                        diff_percentage: diff.percentage,
                        diff_path,
                        expected_path: golden_path,
                    }
                } else {
                    TestResult::Pass {
                        diff_percentage: diff.percentage,
                    }
                }
            }
            Err(GoldenError::NotFound) => {
                // Golden doesn't exist - save rendered as new golden
                self.save_rendered(&rendered);
                TestResult::NewGolden { path: golden_path }
            }
            Err(e) => TestResult::Error { error: e },
        }
    }

    fn render(&self) -> ImageBuffer<Rgba<u8>, Vec<u8>> {
        // Create headless renderer
        let compositor = Compositor::headless(self.width, self.height)
            .with_profile(self.profile.into());

        // Build and render scene
        let view = (self.scene)();
        let quads = compositor.layout_and_render(&view, &self.theme);

        // Read back pixels
        compositor.read_pixels()
    }

    fn golden_path(&self) -> PathBuf {
        PathBuf::from(format!(
            "golden/{}/{}_{}.png",
            self.name,
            self.theme.name(),
            self.profile.name()
        ))
    }

    fn diff_path(&self) -> PathBuf {
        PathBuf::from(format!(
            "target/golden-diffs/{}_{}_{}.png",
            self.name,
            self.theme.name(),
            self.profile.name()
        ))
    }
}

pub enum TestResult {
    Pass { diff_percentage: f32 },
    Fail { diff_percentage: f32, diff_path: PathBuf, expected_path: PathBuf },
    NewGolden { path: PathBuf },
    Error { error: GoldenError },
}
```

### Image Comparison

```rust
// tests/golden/compare.rs

use image::{ImageBuffer, Rgba};

pub struct DiffResult {
    /// Percentage of pixels that differ (0.0 - 100.0)
    pub percentage: f32,

    /// Total number of different pixels
    pub diff_count: u32,

    /// Maximum per-pixel difference
    pub max_diff: u8,

    /// Average per-pixel difference
    pub avg_diff: f32,
}

/// Compare two images and compute difference metrics
pub fn compare_images(
    rendered: &ImageBuffer<Rgba<u8>, Vec<u8>>,
    golden: &ImageBuffer<Rgba<u8>, Vec<u8>>,
) -> DiffResult {
    assert_eq!(rendered.dimensions(), golden.dimensions());

    let (width, height) = rendered.dimensions();
    let total_pixels = width * height;

    let mut diff_count = 0u32;
    let mut max_diff = 0u8;
    let mut total_diff = 0u64;

    for (r_pixel, g_pixel) in rendered.pixels().zip(golden.pixels()) {
        let pixel_diff = pixel_difference(r_pixel, g_pixel);

        if pixel_diff > 0 {
            diff_count += 1;
            max_diff = max_diff.max(pixel_diff);
            total_diff += pixel_diff as u64;
        }
    }

    DiffResult {
        percentage: (diff_count as f32 / total_pixels as f32) * 100.0,
        diff_count,
        max_diff,
        avg_diff: if diff_count > 0 {
            total_diff as f32 / diff_count as f32
        } else {
            0.0
        },
    }
}

/// Compute the maximum channel difference between two pixels
fn pixel_difference(a: &Rgba<u8>, b: &Rgba<u8>) -> u8 {
    let dr = (a[0] as i16 - b[0] as i16).abs() as u8;
    let dg = (a[1] as i16 - b[1] as i16).abs() as u8;
    let db = (a[2] as i16 - b[2] as i16).abs() as u8;
    let da = (a[3] as i16 - b[3] as i16).abs() as u8;

    dr.max(dg).max(db).max(da)
}

/// Generate a visual diff image highlighting differences
pub fn generate_diff_image(
    rendered: &ImageBuffer<Rgba<u8>, Vec<u8>>,
    golden: &ImageBuffer<Rgba<u8>, Vec<u8>>,
) -> ImageBuffer<Rgba<u8>, Vec<u8>> {
    let (width, height) = rendered.dimensions();
    let mut diff = ImageBuffer::new(width, height);

    for (x, y, pixel) in diff.enumerate_pixels_mut() {
        let r_pixel = rendered.get_pixel(x, y);
        let g_pixel = golden.get_pixel(x, y);
        let d = pixel_difference(r_pixel, g_pixel);

        if d == 0 {
            // Same pixel - show grayscale version of golden
            let gray = (g_pixel[0] as u16 + g_pixel[1] as u16 + g_pixel[2] as u16) / 3;
            *pixel = Rgba([gray as u8, gray as u8, gray as u8, 128]);
        } else {
            // Different pixel - show in red, intensity based on difference
            let intensity = ((d as f32 / 255.0) * 255.0) as u8;
            *pixel = Rgba([255, intensity, intensity, 255]);
        }
    }

    diff
}
```

### Scene Definitions

```rust
// tests/golden/scenes.rs

use lumina::View;
use lumina_ui::*;

/// Widget showcase scene with all widget types
pub fn widget_showcase() -> View {
    vstack([
        // Buttons
        section("Buttons", [
            hstack([
                button("Primary").primary(),
                button("Secondary").secondary(),
                button("Ghost").ghost(),
                button("Danger").danger(),
            ]).spacing(8.0),
        ]),

        // Inputs
        section("Inputs", [
            text_input("").placeholder("Text input"),
            text_input("Hello World"),
            text_input("").placeholder("Disabled").disabled(true),
        ]),

        // Checkboxes
        section("Checkboxes", [
            checkbox(false, "Unchecked"),
            checkbox(true, "Checked"),
            checkbox(false, "Disabled").disabled(true),
        ]),

        // Sliders
        section("Sliders", [
            slider(0.0, 0.0..=100.0),
            slider(50.0, 0.0..=100.0),
            slider(100.0, 0.0..=100.0),
        ]),
    ])
    .spacing(24.0)
    .padding(32.0)
}

/// Button states scene
pub fn button_states() -> View {
    vstack([
        // Normal states
        section("Normal", [
            hstack([
                button("Default"),
                button("Hovered").force_hover(true),
                button("Pressed").force_pressed(true),
                button("Focused").force_focused(true),
            ]).spacing(8.0),
        ]),

        // Disabled states
        section("Disabled", [
            hstack([
                button("Primary").primary().disabled(true),
                button("Secondary").secondary().disabled(true),
                button("Ghost").ghost().disabled(true),
            ]).spacing(8.0),
        ]),
    ])
    .spacing(24.0)
    .padding(32.0)
}

/// Glass effects scene
pub fn glass_effects() -> View {
    zstack([
        // Vibrant background
        gradient_background([
            Color::from_hex(0xFF6B6B),
            Color::from_hex(0x4ECDC4),
            Color::from_hex(0x45B7D1),
        ]),

        // Glass panels
        vstack([
            glass_panel("Frosted Glass", BackdropConfig::frosted_glass()),
            glass_panel("Vibrant Dark", BackdropConfig::vibrant_dark()),
            glass_panel("Ultra Thin", BackdropConfig::ultra_thin()),
            glass_panel("Thick Material", BackdropConfig::thick()),
        ])
        .spacing(16.0)
        .padding(32.0),
    ])
}

/// Focus states scene
pub fn focus_states() -> View {
    vstack([
        section("Focus Rings", [
            button("Focused Button").force_focused(true),
            text_input("").placeholder("Focused Input").force_focused(true),
            checkbox(true, "Focused Checkbox").force_focused(true),
        ]),
    ])
    .spacing(16.0)
    .padding(32.0)
}

// Helper functions
fn section(title: &str, children: impl IntoViewTuple) -> View {
    vstack([
        label(title).font_size(18.0).bold(),
        vstack(children).spacing(8.0),
    ])
    .spacing(12.0)
}

fn glass_panel(title: &str, config: BackdropConfig) -> View {
    panel()
        .backdrop(config)
        .corner_radius(12.0)
        .padding(16.0)
        .child(label(title).font_size(15.0))
}
```

### Test Macros

```rust
// tests/golden/macros.rs

/// Generate golden image tests for all theme/profile combinations
#[macro_export]
macro_rules! golden_test {
    ($name:ident, $scene:expr) => {
        mod $name {
            use super::*;

            #[test]
            fn frosted_quality() {
                GoldenTest {
                    name: stringify!($name),
                    theme: Box::new(FrostedTheme),
                    profile: PerformanceProfile::Quality,
                    width: 800,
                    height: 600,
                    scene: $scene,
                    threshold: 0.1,
                }
                .run()
                .assert_pass();
            }

            #[test]
            fn obsidian_quality() {
                GoldenTest {
                    name: stringify!($name),
                    theme: Box::new(ObsidianTheme),
                    profile: PerformanceProfile::Quality,
                    width: 800,
                    height: 600,
                    scene: $scene,
                    threshold: 0.1,
                }
                .run()
                .assert_pass();
            }

            #[test]
            fn material_quality() {
                GoldenTest {
                    name: stringify!($name),
                    theme: Box::new(MaterialTheme::light(Color::from_hex(0x6200EE))),
                    profile: PerformanceProfile::Quality,
                    width: 800,
                    height: 600,
                    scene: $scene,
                    threshold: 0.1,
                }
                .run()
                .assert_pass();
            }

            #[test]
            fn high_contrast_quality() {
                GoldenTest {
                    name: stringify!($name),
                    theme: Box::new(HighContrastTheme::dark()),
                    profile: PerformanceProfile::Quality,
                    width: 800,
                    height: 600,
                    scene: $scene,
                    threshold: 0.1,
                }
                .run()
                .assert_pass();
            }
        }
    };
}

/// Generate profile comparison tests for glass effects
#[macro_export]
macro_rules! profile_test {
    ($name:ident, $scene:expr) => {
        mod $name {
            use super::*;

            #[test]
            fn ultra() {
                GoldenTest {
                    name: stringify!($name),
                    theme: Box::new(ObsidianTheme),
                    profile: PerformanceProfile::Ultra,
                    width: 800,
                    height: 600,
                    scene: $scene,
                    threshold: 0.1,
                }
                .run()
                .assert_pass();
            }

            #[test]
            fn quality() {
                GoldenTest {
                    name: stringify!($name),
                    theme: Box::new(ObsidianTheme),
                    profile: PerformanceProfile::Quality,
                    width: 800,
                    height: 600,
                    scene: $scene,
                    threshold: 0.1,
                }
                .run()
                .assert_pass();
            }

            #[test]
            fn balanced() {
                GoldenTest {
                    name: stringify!($name),
                    theme: Box::new(ObsidianTheme),
                    profile: PerformanceProfile::Balanced,
                    width: 800,
                    height: 600,
                    scene: $scene,
                    threshold: 0.1,
                }
                .run()
                .assert_pass();
            }

            #[test]
            fn performance() {
                GoldenTest {
                    name: stringify!($name),
                    theme: Box::new(ObsidianTheme),
                    profile: PerformanceProfile::Performance,
                    width: 800,
                    height: 600,
                    scene: $scene,
                    threshold: 0.1,
                }
                .run()
                .assert_pass();
            }

            #[test]
            fn minimal() {
                GoldenTest {
                    name: stringify!($name),
                    theme: Box::new(ObsidianTheme),
                    profile: PerformanceProfile::Minimal,
                    width: 800,
                    height: 600,
                    scene: $scene,
                    threshold: 0.1,
                }
                .run()
                .assert_pass();
            }
        }
    };
}
```

### Test Definitions

```rust
// tests/golden_tests.rs

#[cfg(feature = "golden-tests")]
mod golden;

use golden::*;
use lumina_ui::*;

// Widget tests - all themes
golden_test!(widget_showcase, scenes::widget_showcase);
golden_test!(button_states, scenes::button_states);
golden_test!(form_controls, scenes::form_controls);
golden_test!(typography, scenes::typography);
golden_test!(list_selection, scenes::list_selection);
golden_test!(focus_states, scenes::focus_states);
golden_test!(disabled_states, scenes::disabled_states);

// Glass effect tests - all profiles
profile_test!(glass_effects, scenes::glass_effects);
profile_test!(shadows_depth, scenes::shadows_depth);
```

## Running Tests

### Basic Usage

```bash
# Run all golden image tests
cargo test --features golden-tests

# Run specific test
cargo test --features golden-tests widget_showcase

# Run tests for specific theme
cargo test --features golden-tests apple_light

# Update golden images (after visual review)
GOLDEN_UPDATE=1 cargo test --features golden-tests
```

### Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `GOLDEN_UPDATE` | Update golden images instead of comparing | `false` |
| `GOLDEN_THRESHOLD` | Override diff threshold (0.0-100.0) | `0.1` |
| `GOLDEN_DIR` | Directory for golden images | `golden/` |
| `GOLDEN_DIFF_DIR` | Directory for diff images | `target/golden-diffs/` |

### CI Configuration

```yaml
# .github/workflows/golden.yml
name: Golden Image Tests

on:
  push:
    branches: [main]
  pull_request:
    branches: [main]

jobs:
  golden:
    runs-on: ubuntu-latest

    steps:
      - uses: actions/checkout@v4
        with:
          lfs: true  # Golden images stored in LFS

      - name: Install system dependencies
        run: |
          sudo apt-get update
          sudo apt-get install -y \
            libvulkan1 \
            mesa-vulkan-drivers \
            libwayland-dev \
            libxkbcommon-dev

      - name: Setup Rust
        uses: dtolnay/rust-action@stable

      - name: Cache cargo
        uses: Swatinem/rust-cache@v2

      - name: Run golden image tests
        run: cargo test --features golden-tests
        env:
          # Use software rendering in CI
          LIBGL_ALWAYS_SOFTWARE: 1

      - name: Upload diff images on failure
        if: failure()
        uses: actions/upload-artifact@v4
        with:
          name: golden-diffs
          path: target/golden-diffs/
          retention-days: 7

  update-golden:
    runs-on: ubuntu-latest
    if: github.event_name == 'workflow_dispatch'

    steps:
      - uses: actions/checkout@v4
        with:
          lfs: true

      - name: Install dependencies
        run: |
          sudo apt-get update
          sudo apt-get install -y \
            libvulkan1 \
            mesa-vulkan-drivers

      - name: Setup Rust
        uses: dtolnay/rust-action@stable

      - name: Update golden images
        run: cargo test --features golden-tests
        env:
          GOLDEN_UPDATE: 1
          LIBGL_ALWAYS_SOFTWARE: 1

      - name: Commit updated goldens
        run: |
          git config user.name "GitHub Actions"
          git config user.email "actions@github.com"
          git add golden/
          git commit -m "Update golden images" || exit 0
          git push
```

## Updating Golden Images

### Workflow

1. **Make visual changes** to widgets or themes

2. **Run tests locally** to see what fails:
   ```bash
   cargo test --features golden-tests
   ```

3. **Review diff images** in `target/golden-diffs/`

4. **If changes are intentional**, update golden images:
   ```bash
   GOLDEN_UPDATE=1 cargo test --features golden-tests
   ```

5. **Commit updated goldens** with your changes:
   ```bash
   git add golden/
   git commit -m "Update golden images for [description]"
   ```

### Review Checklist

Before updating golden images, verify:

- [ ] Changes are intentional and match design requirements
- [ ] All themes look correct
- [ ] All performance profiles render correctly
- [ ] High contrast theme maintains accessibility
- [ ] No visual regressions in unrelated areas

## Directory Structure

```
lumina-ui/
├── golden/                          # Golden reference images
│   ├── widget_showcase/
│   │   ├── apple_light_quality.png
│   │   ├── apple_dark_quality.png
│   │   ├── material_quality.png
│   │   └── high_contrast_quality.png
│   │
│   ├── button_states/
│   │   └── ...
│   │
│   ├── glass_effects/
│   │   ├── apple_dark_ultra.png
│   │   ├── apple_dark_quality.png
│   │   ├── apple_dark_balanced.png
│   │   ├── apple_dark_performance.png
│   │   └── apple_dark_minimal.png
│   │
│   └── ...
│
├── tests/
│   ├── golden/
│   │   ├── mod.rs                   # Test infrastructure
│   │   ├── compare.rs               # Image comparison
│   │   ├── scenes.rs                # Scene definitions
│   │   └── macros.rs                # Test generation macros
│   │
│   └── golden_tests.rs              # Test definitions
│
└── target/
    └── golden-diffs/                # Generated diff images (gitignored)
        └── ...
```

## Troubleshooting

### Common Issues

**Test fails with small diff percentage (<0.5%)**

This is usually caused by floating-point rendering differences between platforms. Consider:
- Increasing the threshold slightly
- Using integer-pixel rendering where possible
- Ensuring consistent GPU/driver versions in CI

**Golden images look different on different machines**

Ensure:
- Same Vulkan/Metal driver version
- Same display scaling (100%)
- Same color profile (sRGB)
- Software rendering enabled in CI (`LIBGL_ALWAYS_SOFTWARE=1`)

**Tests are slow**

- Use `--release` for faster rendering
- Reduce image dimensions for non-visual tests
- Run profile tests only on glass effect scenes

**Memory usage is high**

- Tests run sequentially by default
- Each test creates a new compositor instance
- Consider batching related tests

---

*Document Version: 1.0*
*Last Updated: 2024-12-16*
