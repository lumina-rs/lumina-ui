//! PageContainer Demo
//!
//! Shows the page body wrapper: content caps at a max width and centers on
//! wide windows (side margins appear), and fills on narrow ones. Resize to
//! watch the content stay a readable measure instead of stretching edge to
//! edge.
//!
//! ```bash
//! cargo run --example page_container_demo
//! ```

use lumina_ui::layout::{label, section, vstack};
use lumina_ui::theme::ThemeContext;
use lumina_ui::{page, panel};

fn main() {
    lumina_ui::app("PageContainer Demo")
        .size(1200, 640)
        .min_size(360, 400)
        .build(|_cx| {
            let theme = ThemeContext::current_theme();
            let spacing = theme.spacing();

            // A visible surface so the content's capped, centered bounds are
            // obvious against the window background.
            let card = panel().theme(&*theme).build(vec![
                vstack([
                    section("Readable measure").build(),
                    label(
                        "This content caps at 720 logical px and centers when the \
                         window is wider. Below the cap it fills. Line length stays \
                         comfortable instead of stretching across an ultrawide.",
                    )
                    .wrap(None)
                    .build(),
                ])
                .gap(spacing.sm)
                .build(),
            ]);

            let background = theme.colors().background;
            page(card)
                .max_width(720.0)
                .build()
                .with_style(move |s| s.background(background))
        })
        .run()
        .expect("failed to run app");
}
