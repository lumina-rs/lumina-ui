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

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina_ui::layout::{label, section, vstack};
use lumina_ui::theme::Space;
use lumina_ui::{page, panel};

fn main() {
    lumina_ui::app("PageContainer Demo")
        .size(1200, 640)
        .min_size(360, 400)
        .build(|_cx| {
            // A visible surface so the content's capped, centered bounds are
            // obvious against the window background.
            let card = panel().build(vec![
                vstack([
                    section("Readable measure").build(),
                    label(
                        "This content caps at 720 logical px and centers when the \
                         window is wider. Below the cap it fills. Line length stays \
                         comfortable instead of stretching across an ultrawide.",
                    )
                    .build(),
                ])
                .gap(Space::Sm)
                .build(),
            ]);

            page(card).max_width(720.0).build()
        })
        .run()
        .expect("failed to run app");
}
