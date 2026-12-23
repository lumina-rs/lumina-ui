//! Image widget for displaying pictures with fit modes and accessibility.
//!
//! Wraps an image in a [`View`] with proper sizing, aspect ratio handling,
//! and accessibility attributes. Two sources: [`image_bytes()`] for an
//! encoded file, which the engine decodes and sizes to the box it lands in,
//! and [`image()`] for a texture you minted yourself.
//!
//! Reach for `image_bytes` unless you already hold a [`TextureId`] — it needs
//! no renderer, so it composes anywhere a view is built, and a photograph
//! costs the memory of the box it is drawn in rather than of the file.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::{image, image_bytes};
//! use lumina::ImageFit;
//!
//! // A gallery card from a file on disk
//! let card = image_bytes(std::fs::read("sunset.jpg")?)
//!     .alt("Sunset over the bay")
//!     .fit(ImageFit::Cover)
//!     .width(160.0)
//!     .height(120.0)
//!     .corner_radius(Radius::Lg)
//!     .build();
//!
//! // An avatar from a texture the app already holds
//! let avatar = image(user_avatar)
//!     .alt("User profile picture")
//!     .fit(ImageFit::Cover)
//!     .width(48.0)
//!     .height(48.0)
//!     .corner_radius(Radius::Full)
//!     .build();
//! ```

#[cfg(feature = "raster-images")]
use std::sync::Arc;

use lumina::{Color, ImageFit, LoopMode, Radius, Style, TextureId, View};

/// File extensions [`image_bytes`] can decode: the decoders the engine
/// enables.
///
/// One list for every application that opens image files, so a file dialog's
/// filter and the check behind it cannot drift from each other or from what
/// the engine actually supports.
#[cfg(feature = "raster-images-extra")]
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff", "ico", "tga", "qoi", "pnm", "pbm",
    "pgm", "ppm", "dds", "ff",
];

/// File extensions [`image_bytes`] can decode: the decoders the engine
/// enables (`png`, `jpeg`, `webp`, `gif`). Enable `raster-images-extra` for
/// BMP, TIFF, ICO, TGA, QOI, PNM, DDS, and Farbfeld.
#[cfg(all(feature = "raster-images", not(feature = "raster-images-extra")))]
pub const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif"];

// Theme integration reserved for future tint/opacity theme defaults.

// =============================================================================
// Image Widget Builder
// =============================================================================

/// Where an image widget's pixels come from.
enum Source {
    /// A texture the caller minted, which the widget blends itself.
    Texture(TextureId),
    /// Encoded bytes the engine decodes, sizes, and owns.
    #[cfg(feature = "raster-images")]
    Bytes(Arc<[u8]>),
}

/// Builder for image widgets.
///
/// Created via [`image()`] for a texture you minted or [`image_bytes()`] for
/// an encoded file. Configure with `.fit()`, `.alt()`, `.width()`,
/// `.height()`, then call `.build()` to produce a [`View`].
pub struct Image {
    source: Source,
    fit: ImageFit,
    alt: Option<String>,
    width: Option<f32>,
    height: Option<f32>,
    corner_radius: Radius,
    tint: Option<Color>,
    #[cfg_attr(not(feature = "raster-images"), allow(dead_code))]
    playing: bool,
    #[cfg_attr(not(feature = "raster-images"), allow(dead_code))]
    loop_mode: Option<LoopMode>,
}

/// Creates an image widget builder.
///
/// # Arguments
///
/// * `texture` - A texture ID from [`TextureManager`](lumina::TextureManager)
///
/// # Example
///
/// ```ignore
/// let photo = image(photo_texture)
///     .alt("A beautiful sunset")
///     .fit(ImageFit::Cover)
///     .build();
/// ```
pub fn image(texture: TextureId) -> Image {
    Image::with_source(Source::Texture(texture))
}

/// Creates an image widget builder from encoded image bytes.
///
/// PNG, JPEG, WebP, GIF, BMP, TIFF and more: the engine decodes the bytes,
/// owns the texture, and sizes the decode to the box the widget lands in, so
/// a photograph in a thumbnail grid costs a thumbnail's memory. Rebuilding
/// with the same bytes never decodes again, and EXIF orientation is applied,
/// so a photo shot in portrait renders upright.
///
/// The bytes are held behind an [`Arc`], so cloning them into a rebuilt view
/// is free. Decoding happens off the main thread where the host can be woken
/// for the frame that shows the result; until then the widget renders as its
/// background.
///
/// # Arguments
///
/// * `data` - Encoded image file contents
///
/// # Example
///
/// ```ignore
/// let photo: Arc<[u8]> = std::fs::read("sunset.jpg")?.into();
/// let card = image_bytes(photo)
///     .alt("Sunset over the bay")
///     .fit(ImageFit::Cover)
///     .corner_radius(Radius::Lg)
///     .build();
/// ```
#[cfg(feature = "raster-images")]
pub fn image_bytes(data: impl Into<Arc<[u8]>>) -> Image {
    Image::with_source(Source::Bytes(data.into()))
}

impl Image {
    fn with_source(source: Source) -> Self {
        Self {
            source,
            fit: ImageFit::Cover,
            alt: None,
            width: None,
            height: None,
            corner_radius: Radius::None,
            tint: None,
            playing: true,
            loop_mode: None,
        }
    }

    /// Sets how the image maps to the view's layout box.
    ///
    /// - `Cover` (default): Fill the view, cropping if needed
    /// - `Contain`: Fit within the view, letterboxing if needed
    /// - `Fill`: Stretch to fill exactly
    /// - `ScaleDown`: Like Contain, but never scales up
    pub fn fit(mut self, fit: ImageFit) -> Self {
        self.fit = fit;
        self
    }

    /// Sets the accessibility alt text for screen readers.
    ///
    /// This is important for accessibility. If the image is decorative
    /// (not informative), you can skip this and the image will be marked
    /// as decorative in the accessibility tree.
    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.alt = Some(alt.into());
        self
    }

    /// Sets the width in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets the height in logical pixels.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Sets the corner radius for rounded image display.
    ///
    /// [`Radius::Full`] crops a square image to a circle.
    pub fn corner_radius(mut self, radius: Radius) -> Self {
        self.corner_radius = radius;
        self
    }

    /// Sets a tint color to blend with the image.
    ///
    /// Useful for creating themed icon variants from a single source image.
    ///
    /// Applies to [`image()`] only. A byte-backed image is blended by the
    /// engine, which resolves it at full strength — reach for
    /// [`Style::filter`](lumina::Style::filter) with a colour matrix to
    /// recolour one of those.
    pub fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }

    /// Controls whether an animated [`image_bytes`] source (GIF, APNG,
    /// animated WebP) plays or stays paused (default: `true`).
    ///
    /// Has no effect on static images or [`image()`] texture handles. Under
    /// `prefers-reduced-motion`, animated images automatically pause on frame 0.
    pub fn playing(mut self, playing: bool) -> Self {
        self.playing = playing;
        self
    }

    /// Overrides the container repeat mode of an animated [`image_bytes`]
    /// source (GIF, APNG, animated WebP).
    ///
    /// When omitted, the container's embedded repeat count is honored.
    pub fn loop_mode(mut self, mode: LoopMode) -> Self {
        self.loop_mode = Some(mode);
        self
    }

    /// Builds the image into a [`View`].
    pub fn build(self) -> View {
        let mut style = Style::new()
            .image_fit(self.fit)
            .corner_radius(self.corner_radius);

        if let Some(w) = self.width {
            style = style.width(w);
        }
        if let Some(h) = self.height {
            style = style.height(h);
        }

        let mut view = match self.source {
            Source::Texture(texture) => {
                style = style.texture(texture, 1.0);
                if let Some(tint) = self.tint {
                    style = style.background(tint);
                    // Leaving room in the mix is what lets the tint show through.
                    style.set_texture_mix(0.85);
                }
                View::new().style(style)
            }
            #[cfg(feature = "raster-images")]
            Source::Bytes(data) => {
                let mut v = View::new()
                    .style(style)
                    .raster_image(data)
                    .image_playing(self.playing);
                if let Some(mode) = self.loop_mode {
                    v = v.image_loop_mode(mode);
                }
                v
            }
        };

        view = view.role(lumina::Role::Image);
        if let Some(alt) = self.alt {
            view = view.label(alt);
        }
        view
    }
}

impl From<Image> for View {
    fn from(image: Image) -> Self {
        image.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest valid PNG: one opaque pixel.
    #[cfg(feature = "raster-images")]
    const PIXEL_PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, // signature
        0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, // IHDR length + type
        0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, // 1x1
        0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, // RGBA8, CRC
        0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, // IDAT length + type
        0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, //
        0x0D, 0x0A, 0x2D, 0xB4, // CRC
        0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82, // IEND
    ];

    #[test]
    fn image_default_fit() {
        let img = image(TextureId(1));
        assert_eq!(img.fit, ImageFit::Cover);
    }

    #[test]
    fn image_custom_fit() {
        let img = image(TextureId(1)).fit(ImageFit::Contain);
        assert_eq!(img.fit, ImageFit::Contain);
    }

    #[test]
    fn image_alt_text() {
        let img = image(TextureId(1)).alt("A photo");
        assert_eq!(img.alt.as_deref(), Some("A photo"));
    }

    #[test]
    fn image_dimensions() {
        let img = image(TextureId(1)).width(200.0).height(150.0);
        assert_eq!(img.width, Some(200.0));
        assert_eq!(img.height, Some(150.0));
    }

    #[test]
    fn image_corner_radius() {
        let img = image(TextureId(1)).corner_radius(Radius::Px(8.0));
        assert_eq!(img.corner_radius, Radius::Px(8.0));
    }

    #[test]
    fn image_build_basic() {
        let view = image(TextureId(1)).width(100.0).height(100.0).build();
        // Should have no children (it's a leaf)
        assert!(view.child_views().is_empty());
    }

    #[test]
    fn image_build_with_tint() {
        let view = image(TextureId(1)).tint(Color::RED).build();
        assert!(view.child_views().is_empty());
    }

    #[test]
    fn image_circular_avatar() {
        let view = image(TextureId(1))
            .width(48.0)
            .height(48.0)
            .corner_radius(Radius::Px(24.0))
            .fit(ImageFit::Cover)
            .alt("User avatar")
            .build();
        assert!(view.child_views().is_empty());
    }

    #[cfg(feature = "raster-images")]
    #[test]
    fn image_bytes_defaults_match_image() {
        let img = image_bytes(PIXEL_PNG);
        assert_eq!(img.fit, ImageFit::Cover);
        assert!(img.alt.is_none());
        assert!(img.width.is_none());
        assert!(img.height.is_none());
        assert_eq!(img.corner_radius, Radius::None);
        assert!(matches!(img.source, Source::Bytes(_)));
    }

    #[cfg(feature = "raster-images")]
    #[test]
    fn image_bytes_takes_the_whole_builder() {
        let img = image_bytes(PIXEL_PNG)
            .fit(ImageFit::Contain)
            .alt("Sunset over the bay")
            .width(240.0)
            .height(180.0)
            .corner_radius(Radius::Px(8.0));

        assert_eq!(img.fit, ImageFit::Contain);
        assert_eq!(img.alt.as_deref(), Some("Sunset over the bay"));
        assert_eq!(img.width, Some(240.0));
        assert_eq!(img.height, Some(180.0));
        assert_eq!(img.corner_radius, Radius::Px(8.0));
    }

    /// The point of the widget over a bare `View`: a gallery card is labelled
    /// and typed for a screen reader without the caller remembering to.
    #[cfg(feature = "raster-images")]
    #[test]
    fn image_bytes_builds_an_accessible_leaf() {
        let view = image_bytes(PIXEL_PNG).alt("Sunset over the bay").build();

        assert_eq!(view.a11y().role, lumina::Role::Image);
        assert_eq!(view.a11y().label.as_deref(), Some("Sunset over the bay"));
        assert!(view.child_views().is_empty(), "an image is a leaf");
    }

    /// A decorative image still carries the role, so it is announced as an
    /// image rather than as an unlabelled group.
    #[test]
    fn an_unlabelled_image_still_carries_its_role() {
        #[cfg(feature = "raster-images")]
        {
            let view = image_bytes(PIXEL_PNG).build();
            assert_eq!(view.a11y().role, lumina::Role::Image);
            assert!(view.a11y().label.is_none());
        }

        let view = image(TextureId(1)).build();
        assert_eq!(view.a11y().role, lumina::Role::Image);
    }

    /// A cloned `Arc` is what a rebuilt view carries, so rebuilding costs a
    /// refcount rather than a copy of the file.
    #[cfg(feature = "raster-images")]
    #[test]
    fn image_bytes_shares_its_data() {
        let data: Arc<[u8]> = PIXEL_PNG.into();
        let _first = image_bytes(Arc::clone(&data));
        let _second = image_bytes(Arc::clone(&data));
        assert_eq!(
            Arc::strong_count(&data),
            3,
            "the source is shared, not copied"
        );
    }

    #[cfg(feature = "raster-images")]
    #[test]
    fn image_extensions_include_gif_by_default() {
        assert!(
            IMAGE_EXTENSIONS.contains(&"gif"),
            "animated GIFs should be accepted under default raster-images"
        );
    }

    #[cfg(feature = "raster-images")]
    #[test]
    fn image_bytes_forwards_animation_playback_controls() {
        let img = image_bytes(PIXEL_PNG)
            .playing(false)
            .loop_mode(LoopMode::OnceAndHold);
        assert!(!img.playing);
        assert_eq!(img.loop_mode, Some(LoopMode::OnceAndHold));

        let view = img.build();
        assert_eq!(view.a11y().role, lumina::Role::Image);
        assert!(view.child_views().is_empty());
    }
}
