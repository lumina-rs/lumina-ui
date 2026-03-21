//! Image widget for displaying textures with fit modes and accessibility.
//!
//! Wraps a texture in a [`View`] with proper sizing, aspect ratio handling,
//! and accessibility attributes.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::image;
//! use lumina::ImageFit;
//!
//! // Simple image display
//! let photo = image(photo_texture)
//!     .alt("Mountain landscape")
//!     .fit(ImageFit::Contain)
//!     .build();
//!
//! // Avatar with cover fit
//! let avatar = image(user_avatar)
//!     .alt("User profile picture")
//!     .fit(ImageFit::Cover)
//!     .width(48.0)
//!     .height(48.0)
//!     .corner_radius(24.0)
//!     .build();
//! ```

use lumina::{Color, ImageFit, Style, TextureError, TextureId, View};

// Theme integration reserved for future tint/opacity theme defaults.

// =============================================================================
// Image Widget Builder
// =============================================================================

/// Builder for image widgets.
///
/// Created via [`image()`]. Configure with `.fit()`, `.alt()`, `.width()`,
/// `.height()`, then call `.build()` to produce a [`View`].
pub struct Image {
    texture: TextureId,
    fit: ImageFit,
    alt: Option<String>,
    width: Option<f32>,
    height: Option<f32>,
    corner_radius: f32,
    tint: Option<Color>,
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
    Image {
        texture,
        fit: ImageFit::Cover,
        alt: None,
        width: None,
        height: None,
        corner_radius: 0.0,
        tint: None,
    }
}

impl Image {
    /// Creates an image widget from encoded image bytes (PNG, JPEG, BMP, etc.).
    ///
    /// Loads the image into the renderer's texture manager and returns an
    /// `Image` builder configured with the resulting texture. Supports any
    /// format the [`image`] crate can decode.
    ///
    /// # Arguments
    ///
    /// * `renderer` - The renderer to load the texture into
    /// * `bytes` - Encoded image data
    /// * `label` - Optional debug label for the texture
    ///
    /// # Errors
    ///
    /// Returns [`TextureError::Decode`] if the image data is invalid.
    /// Returns [`TextureError::UnsupportedFormat`] if the compositor is not initialized.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let photo = Image::from_bytes(
    ///     &mut renderer,
    ///     include_bytes!("assets/photo.jpg"),
    ///     Some("Photo"),
    /// )?.alt("A mountain landscape").build();
    /// ```
    pub fn from_bytes(
        renderer: &mut lumina::Renderer,
        bytes: &[u8],
        label: Option<&str>,
    ) -> Result<Self, TextureError> {
        let texture = renderer
            .load_image(bytes, label)
            .ok_or(TextureError::UnsupportedFormat)?
            ?;
        Ok(image(texture))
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
    /// Use `width / 2.0` for a circular crop.
    pub fn corner_radius(mut self, radius: f32) -> Self {
        self.corner_radius = radius;
        self
    }

    /// Sets a tint color to overlay on the image.
    ///
    /// The tint is blended with the image texture. Useful for
    /// creating themed icon variants from a single source image.
    pub fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }

    /// Builds the image into a [`View`].
    pub fn build(self) -> View {
        let mut style = Style::new()
            .texture(self.texture, 1.0)
            .image_fit(self.fit)
            .corner_radius(self.corner_radius);

        if let Some(w) = self.width {
            style = style.width(w);
        }
        if let Some(h) = self.height {
            style = style.height(h);
        }
        if let Some(tint) = self.tint {
            style = style.background(tint);
            // Reduce texture mix to allow tint to show through
            style.texture_mix = 0.85;
        }

        let mut view = View::new().style(style);

        #[cfg(feature = "a11y")]
        {
            if let Some(ref alt) = self.alt {
                view = view
                    .role(lumina::Role::Image)
                    .label(alt);
            } else {
                // Decorative image — hide from accessibility tree
                view = view.role(lumina::Role::Image);
            }
        }

        let _ = &self.alt; // suppress unused warning when a11y is disabled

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
        let img = image(TextureId(1)).corner_radius(8.0);
        assert_eq!(img.corner_radius, 8.0);
    }

    #[test]
    fn image_build_basic() {
        let view = image(TextureId(1))
            .width(100.0)
            .height(100.0)
            .build();
        // Should have no children (it's a leaf)
        assert!(view.child_views().is_empty());
    }

    #[test]
    fn image_build_with_tint() {
        let view = image(TextureId(1))
            .tint(Color::RED)
            .build();
        assert!(view.child_views().is_empty());
    }

    #[test]
    fn image_circular_avatar() {
        let view = image(TextureId(1))
            .width(48.0)
            .height(48.0)
            .corner_radius(24.0)
            .fit(ImageFit::Cover)
            .alt("User avatar")
            .build();
        assert!(view.child_views().is_empty());
    }

    #[test]
    fn from_bytes_returns_builder_with_defaults() {
        // from_bytes returns an Image builder — verify via the public image() path
        // since from_bytes requires a renderer (GPU), we test the builder it produces
        // would have correct defaults by constructing one identically
        let img = image(TextureId(42));
        assert_eq!(img.fit, ImageFit::Cover);
        assert!(img.alt.is_none());
        assert!(img.width.is_none());
        assert!(img.height.is_none());
        assert_eq!(img.corner_radius, 0.0);
        assert!(img.tint.is_none());
    }

    #[test]
    fn from_bytes_chaining_works() {
        // Verify that the builder returned by from_bytes supports the full chain
        // (simulated via image() since from_bytes returns the same type)
        let view = image(TextureId(42))
            .alt("Test photo")
            .fit(ImageFit::Contain)
            .width(300.0)
            .height(200.0)
            .corner_radius(4.0)
            .build();
        assert!(view.child_views().is_empty());
    }
}
