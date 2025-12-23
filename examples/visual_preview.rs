//! Visual Preview Generator
//!
//! Generates PNG preview images of all widgets for visual inspection.
//! This is essential for verifying that widgets render correctly.
//!
//! # Usage
//!
//! ```bash
//! # Generate all preview images
//! cargo run --example visual_preview
//!
//! # Images are saved to previews/ directory
//! ls previews/
//! ```
//!
//! # For AI Agents
//!
//! After making visual changes to widgets, ALWAYS run this command and
//! inspect the generated images. Use the Read tool to view the PNG files
//! in the previews/ directory.

use std::fs;
use std::path::Path;

use lumina::{
    GlyphAtlas, PositionedText, TextRenderer, View, ViewTree,
    backend::headless::{HeadlessConfig, HeadlessContext},
};
use lumina_ui::layout::{hstack, label, vstack, spacer};
use lumina_ui::widgets::{button, ButtonVariant};
use lumina_ui::{frosted_palette, obsidian_palette};

const PREVIEW_WIDTH: u32 = 600;
const PREVIEW_HEIGHT: u32 = 400;

/// A preview scene with a name and view builder.
struct PreviewScene {
    name: &'static str,
    description: &'static str,
    view: View,
    /// Background color for this scene (light vs dark)
    background: lumina::Color,
}

fn main() {
    env_logger::init();

    println!("Visual Preview Generator");
    println!("========================\n");

    // Create previews directory
    let preview_dir = Path::new("previews");
    if !preview_dir.exists() {
        fs::create_dir_all(preview_dir).expect("Failed to create previews directory");
    }

    // Generate all preview scenes
    let scenes = create_scenes();

    println!("Generating {} preview images...\n", scenes.len());

    // Initialize rendering
    let (mut context, mut text_renderer, mut glyph_atlas) = pollster::block_on(async {
        let config = HeadlessConfig::new(PREVIEW_WIDTH, PREVIEW_HEIGHT)
            .force_software(std::env::var("LIBGL_ALWAYS_SOFTWARE").is_ok());

        let context = HeadlessContext::new(config)
            .await
            .expect("Failed to create headless context");

        let text_renderer = TextRenderer::new();
        let glyph_atlas = GlyphAtlas::new(context.device(), GlyphAtlas::DEFAULT_SIZE);

        (context, text_renderer, glyph_atlas)
    });

    // Render each scene
    for scene in scenes {
        print!("  {} - {}... ", scene.name, scene.description);

        match render_scene(
            &mut context,
            &mut text_renderer,
            &mut glyph_atlas,
            scene.view,
            scene.background,
        ) {
            Ok(pixels) => {
                let path = preview_dir.join(format!("{}.png", scene.name));
                save_png(&path, &pixels, PREVIEW_WIDTH, PREVIEW_HEIGHT);
                println!("saved to {}", path.display());
            }
            Err(e) => {
                println!("FAILED: {}", e);
            }
        }
    }

    println!("\nDone! Preview images saved to previews/");
    println!("\nTo inspect images:");
    println!("  - Open previews/ directory in a file browser");
    println!("  - Or use: open previews/ (macOS)");
    println!("  - Or use: xdg-open previews/ (Linux)");
}

fn create_scenes() -> Vec<PreviewScene> {
    vec![
        // ==========================================================================
        // LIGHT THEME SCENES (Frosted)
        // ==========================================================================

        // Button variants
        PreviewScene {
            name: "button_variants",
            description: "All button variants in a row",
            background: frosted_palette::BACKGROUND,
            view: centered(
                hstack([
                    button("Primary").variant(ButtonVariant::Primary).build(),
                    button("Secondary").variant(ButtonVariant::Secondary).build(),
                    button("Ghost").variant(ButtonVariant::Ghost).build(),
                    button("Danger").variant(ButtonVariant::Danger).build(),
                ])
                .gap(12.0)
                .build()
            ),
        },

        // Button states
        PreviewScene {
            name: "button_states",
            description: "Normal, hovered, pressed states",
            background: frosted_palette::BACKGROUND,
            view: centered(
                vstack([
                    label("Button States").font_size(18.0).color(frosted_palette::TEXT_PRIMARY).build(),
                    hstack([
                        button("Normal").build(),
                        button("Hovered").hovered(true).build(),
                        button("Pressed").pressed(true).build(),
                    ])
                    .gap(12.0)
                    .build(),
                ])
                .gap(16.0)
                .build()
            ),
        },

        // Button with focus
        PreviewScene {
            name: "button_focused",
            description: "Focused button with focus ring",
            background: frosted_palette::BACKGROUND,
            view: centered(
                button("Focused Button")
                    .focused(true)
                    .build()
            ),
        },

        // Disabled buttons
        PreviewScene {
            name: "button_disabled",
            description: "Disabled button states",
            background: frosted_palette::BACKGROUND,
            view: centered(
                hstack([
                    button("Disabled Primary")
                        .variant(ButtonVariant::Primary)
                        .disabled(true)
                        .build(),
                    button("Disabled Secondary")
                        .variant(ButtonVariant::Secondary)
                        .disabled(true)
                        .build(),
                ])
                .gap(12.0)
                .build()
            ),
        },

        // Layout: vstack
        PreviewScene {
            name: "layout_vstack",
            description: "Vertical stack layout",
            background: frosted_palette::BACKGROUND,
            view: centered(
                vstack([
                    button("Top").build(),
                    button("Middle").build(),
                    button("Bottom").build(),
                ])
                .gap(8.0)
                .build()
            ),
        },

        // Layout: hstack with spacer
        PreviewScene {
            name: "layout_hstack_spacer",
            description: "Horizontal stack with spacer",
            background: frosted_palette::BACKGROUND,
            view: vstack([
                hstack([
                    button("Left").build(),
                    spacer().into(),
                    button("Right").build(),
                ])
                .padding(24.0)
                .build(),
            ])
            .build(),
        },

        // Text rendering verification
        PreviewScene {
            name: "text_centering",
            description: "Verify text is vertically centered",
            background: frosted_palette::BACKGROUND,
            view: centered(
                vstack([
                    label("Text Centering Test").font_size(18.0).color(frosted_palette::TEXT_PRIMARY).build(),
                    label("Text should be vertically centered in buttons:").font_size(13.0).color(frosted_palette::TEXT_SECONDARY).build(),
                    hstack([
                        button("Ay").build(),  // Has ascenders and descenders
                        button("gj").build(),  // Has descenders
                        button("MI").build(),  // Tall letters
                        button("ace").build(), // Short letters
                    ])
                    .gap(8.0)
                    .build(),
                    label("Button height should be 36px, not larger").font_size(13.0).color(frosted_palette::TEXT_SECONDARY).build(),
                ])
                .gap(12.0)
                .build()
            ),
        },

        // Full demo layout
        PreviewScene {
            name: "demo_layout",
            description: "Demo app layout",
            background: frosted_palette::BACKGROUND,
            view: vstack([
                label("Lumina UI Demo").font_size(24.0).color(frosted_palette::TEXT_PRIMARY).build(),
                hstack([
                    button("Primary").variant(ButtonVariant::Primary).build(),
                    button("Secondary").variant(ButtonVariant::Secondary).build(),
                    button("Ghost").variant(ButtonVariant::Ghost).build(),
                    button("Danger").variant(ButtonVariant::Danger).build(),
                ])
                .gap(12.0)
                .build(),
                spacer().min(16.0).into(),
                label("Clicks: 0").font_size(16.0).color(frosted_palette::TEXT_PRIMARY).build(),
                spacer().into(),
                vstack([
                    label("Tab / Arrow keys: Navigate buttons").font_size(13.0).color(frosted_palette::TEXT_SECONDARY).build(),
                    label("Enter / Space: Click focused button").font_size(13.0).color(frosted_palette::TEXT_SECONDARY).build(),
                ])
                .gap(4.0)
                .build(),
            ])
            .gap(8.0)
            .padding(32.0)
            .build(),
        },

        // ==========================================================================
        // DARK THEME SCENES (Obsidian)
        // ==========================================================================

        // Dark button variants
        PreviewScene {
            name: "dark_button_variants",
            description: "Dark theme button variants",
            background: obsidian_palette::BACKGROUND,
            view: centered(
                hstack([
                    button("Primary").dark().variant(ButtonVariant::Primary).build(),
                    button("Secondary").dark().variant(ButtonVariant::Secondary).build(),
                    button("Ghost").dark().variant(ButtonVariant::Ghost).build(),
                    button("Danger").dark().variant(ButtonVariant::Danger).build(),
                ])
                .gap(12.0)
                .build()
            ),
        },

        // Dark button states
        PreviewScene {
            name: "dark_button_states",
            description: "Dark theme hover/pressed states",
            background: obsidian_palette::BACKGROUND,
            view: centered(
                vstack([
                    label("Button States (Dark)").font_size(18.0).color(obsidian_palette::TEXT_PRIMARY).build(),
                    hstack([
                        button("Normal").dark().build(),
                        button("Hovered").dark().hovered(true).build(),
                        button("Pressed").dark().pressed(true).build(),
                    ])
                    .gap(12.0)
                    .build(),
                ])
                .gap(16.0)
                .build()
            ),
        },

        // Dark button with focus
        PreviewScene {
            name: "dark_button_focused",
            description: "Dark theme focused button",
            background: obsidian_palette::BACKGROUND,
            view: centered(
                button("Focused Button")
                    .dark()
                    .focused(true)
                    .build()
            ),
        },

        // Dark disabled buttons
        PreviewScene {
            name: "dark_button_disabled",
            description: "Dark theme disabled states",
            background: obsidian_palette::BACKGROUND,
            view: centered(
                hstack([
                    button("Disabled Primary")
                        .dark()
                        .variant(ButtonVariant::Primary)
                        .disabled(true)
                        .build(),
                    button("Disabled Secondary")
                        .dark()
                        .variant(ButtonVariant::Secondary)
                        .disabled(true)
                        .build(),
                ])
                .gap(12.0)
                .build()
            ),
        },

        // Dark text centering
        PreviewScene {
            name: "dark_text_centering",
            description: "Dark theme text centering",
            background: obsidian_palette::BACKGROUND,
            view: centered(
                vstack([
                    label("Text Centering (Dark)").font_size(18.0).color(obsidian_palette::TEXT_PRIMARY).build(),
                    hstack([
                        button("Ay").dark().build(),
                        button("gj").dark().build(),
                        button("MI").dark().build(),
                        button("ace").dark().build(),
                    ])
                    .gap(8.0)
                    .build(),
                ])
                .gap(12.0)
                .build()
            ),
        },

        // Dark demo layout
        PreviewScene {
            name: "dark_demo_layout",
            description: "Dark theme demo layout",
            background: obsidian_palette::BACKGROUND,
            view: vstack([
                label("Lumina UI Demo (Dark)").font_size(24.0).color(obsidian_palette::TEXT_PRIMARY).build(),
                hstack([
                    button("Primary").dark().variant(ButtonVariant::Primary).build(),
                    button("Secondary").dark().variant(ButtonVariant::Secondary).build(),
                    button("Ghost").dark().variant(ButtonVariant::Ghost).build(),
                    button("Danger").dark().variant(ButtonVariant::Danger).build(),
                ])
                .gap(12.0)
                .build(),
                spacer().min(16.0).into(),
                label("Clicks: 0").font_size(16.0).color(obsidian_palette::TEXT_PRIMARY).build(),
                spacer().into(),
                vstack([
                    label("Tab / Arrow keys: Navigate buttons").font_size(13.0).color(obsidian_palette::TEXT_SECONDARY).build(),
                    label("Enter / Space: Click focused button").font_size(13.0).color(obsidian_palette::TEXT_SECONDARY).build(),
                ])
                .gap(4.0)
                .build(),
            ])
            .gap(8.0)
            .padding(32.0)
            .build(),
        },

        // ==========================================================================
        // COMPARISON SCENE
        // ==========================================================================

        // Side by side comparison (on neutral gray)
        PreviewScene {
            name: "theme_comparison",
            description: "Light vs dark side by side",
            background: lumina::Color::from_rgb(0.5, 0.5, 0.5), // Neutral gray
            view: hstack([
                // Light theme buttons
                vstack([
                    label("Frosted (Light)").font_size(14.0).color(frosted_palette::TEXT_PRIMARY).build(),
                    button("Primary").light().build(),
                    button("Ghost").light().variant(ButtonVariant::Ghost).build(),
                ])
                .gap(8.0)
                .padding(16.0)
                .build(),

                // Dark theme buttons
                vstack([
                    label("Obsidian (Dark)").font_size(14.0).color(obsidian_palette::TEXT_PRIMARY).build(),
                    button("Primary").dark().build(),
                    button("Ghost").dark().variant(ButtonVariant::Ghost).build(),
                ])
                .gap(8.0)
                .padding(16.0)
                .build(),
            ])
            .gap(32.0)
            .center()
            .build(),
        },
    ]
}

/// Centers a view in a padded container.
fn centered(view: View) -> View {
    vstack([view])
        .center()
        .padding(32.0)
        .build()
}

/// Renders a scene to pixels.
fn render_scene(
    context: &mut HeadlessContext,
    text_renderer: &mut TextRenderer,
    glyph_atlas: &mut GlyphAtlas,
    view: View,
    background: lumina::Color,
) -> Result<Vec<u8>, String> {
    let mut tree = ViewTree::new(view).map_err(|e| e.to_string())?;

    // Compute layout WITH text measurement
    tree.compute_layout_with_text(
        PREVIEW_WIDTH as f32,
        PREVIEW_HEIGHT as f32,
        text_renderer,
    ).map_err(|e| e.to_string())?;

    // Generate quads and positioned text
    let (quads, positioned_text) = tree.generate_render_data();

    // Convert positioned text to text instances
    let text_instances = render_positioned_text(
        &positioned_text,
        text_renderer,
        glyph_atlas,
        context.queue(),
    );

    // Clear color from scene background
    let clear_color = wgpu::Color {
        r: background.r as f64,
        g: background.g as f64,
        b: background.b as f64,
        a: 1.0,
    };

    // Convert high-level Quads to GPU instances
    let instances: Vec<lumina::QuadInstance> = quads.into_iter().map(Into::into).collect();

    // Render quads first (with clear)
    context.render(&instances, clear_color);

    // Render text on top (without clear, preserving quads)
    if !text_instances.is_empty() {
        let atlas_bind_group = context.create_text_atlas_bind_group(glyph_atlas.texture_view());
        context.render_text(&text_instances, &atlas_bind_group, None);
    }

    Ok(context.read_pixels())
}

/// Converts PositionedText to TextInstances.
fn render_positioned_text(
    positioned_text: &[PositionedText],
    text_renderer: &mut TextRenderer,
    glyph_atlas: &mut GlyphAtlas,
    queue: &wgpu::Queue,
) -> Vec<lumina::TextInstance> {
    let mut instances = Vec::new();

    for pt in positioned_text {
        let buffer = text_renderer.create_buffer(
            &pt.text,
            pt.font_size,
            pt.line_height,
        );

        instances.extend(text_renderer.prepare_buffer(
            &buffer,
            glyph_atlas,
            queue,
            [pt.x, pt.y],
            pt.color,
        ));
    }

    instances
}

/// Saves pixels as a PNG file.
fn save_png(path: &Path, pixels: &[u8], width: u32, height: u32) {
    let img = image::RgbaImage::from_raw(width, height, pixels.to_vec())
        .expect("Failed to create image from pixels");
    img.save(path).expect("Failed to save PNG file");
}
