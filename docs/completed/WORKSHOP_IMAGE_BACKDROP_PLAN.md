# Workshop Image Backdrop Plan

**Status:** Complete (2026-09-09), on lumina's `docs/completed/RASTER_IMAGE_SOURCE_PLAN.md`. Landed as written; the `image` dev-dependency removal had already shipped with the `resolve_images` adoption. The Image… button and its dialog live in library scene code, so they are gated on the `file-dialogs` feature (which forwards `lumina/desktop`, on by default) rather than only on the target.

**Goal:** the Glass Workshop accepts any image file as the canvas backdrop, by file dialog or by dropping a file on the window. The five built-in patterns (checkerboard, solid, gradients, text) stay; an image is a sixth kind of backdrop, not a mode. A photo is the backdrop glass most often floats over in real applications, and it exposes what the synthetic patterns cannot: how blur, vibrancy, and displacement treat natural color and detail.

---

## Current state

`BackdropPattern` (`src/example_scenes/glass_workshop/state.rs`) is a `Copy` enum of five parameterized patterns. `backdrop_view` (`backdrop.rs`) turns one into an absolutely positioned view that fills the 400×300 scene frame. The canvas chrome (`canvas.rs`) offers them through a `select` whose options are a `const` array, matched to the current pattern by discriminant. Goldens render `scene_frame(&state)` at scene-frame size through `WidgetTestHarness`, which calls the engine's image resolve pass in `view_to_tree`.

What exists for the input side, both desktop-only:

- `AppBuilder::on_file_drop` delivers `FileDropEvent::{Hovered, Dropped, Cancelled}` with a path.
- `lumina::FileDialog::open_file(FileDialogConfig)` with a `FileFilter`, blocking on the main thread. lumina-builder's open-project flow is the precedent.

The example already quits through `std::process::exit`, so it is desktop-only and the `#[cfg(not(target_arch = "wasm32"))]` gates below match the file it lives in.

---

## Design

### State

```rust
/// Encoded image bytes for an image backdrop. Compared and hashed by content
/// hash so `Signal::set` dedupes without touching the bytes.
#[derive(Clone)]
pub struct BackdropImage {
    pub data: Arc<[u8]>,
    pub hash: u64,
}
impl PartialEq for BackdropImage { /* hash equality */ }
impl fmt::Debug for BackdropImage { /* hash + byte length, never the bytes */ }

pub enum BackdropPattern {
    // existing five variants unchanged
    /// A user-supplied image, cover-fit to the scene frame.
    Image(BackdropImage),
}
```

`BackdropPattern` drops `Copy` (keeps `Clone, Debug, PartialEq`). The one place that relied on `Copy`, the select handler indexing `BACKDROP_OPTIONS`, clones instead. The `const` options array is unchanged: `Image` never appears in it because there is no default image.

`WorkshopState::set_backdrop_image(&self, path: &Path) -> Result<(), io::Error>` reads the file and sets `backdrop`. Both input paths call it, so the dialog and drop routes cannot drift. It gates on the file extension against the same list the dialog filter advertises (the decoders lumina enables), returning an `InvalidData` error naming the extension for anything else. A file with a valid extension that fails to decode is the engine's warning; see the fallback background below.

### Backdrop view

```rust
BackdropPattern::Image(img) => image_view(img, scene_w, scene_h)

fn image_view(img: &BackdropImage, w: f32, h: f32) -> View {
    View::new()
        .style(scene_rect_style(w, h).background(Color::rgba(128, 128, 128, 255)))
        .raster_image(img.data.clone())
        .image_fit(ImageFit::Cover)
        .role(Role::Image)
        .label("Backdrop image")
}
```

`Cover` because the scene frame is a fixed 4:3 box and the backdrop must fill it; letterboxing would put the frame's empty black around the image and hand the glass panels nothing to sample at the edges. The mid-gray background is the same neutral the Solid option uses and is what shows if the bytes fail to decode, instead of the frame's empty black. The image is scene content, not chrome, so its colors are not themed, matching the checkerboard and text backdrops.

### Chrome

An **Image…** button joins the chrome row after the Backdrop and Zoom pairs, using the theme's secondary button surface so it reads as a tool action, not a primary one. It opens:

```rust
FileDialogConfig::new()
    .title("Choose backdrop image")
    .filter(FileFilter { name: "Images", extensions: IMAGE_EXTENSIONS })
```

and calls `set_backdrop_image` with the result. `IMAGE_EXTENSIONS` is one `const` in `state.rs`, the source of truth for both the filter and the extension gate. A read or extension error surfaces through `FileDialog::error` with the path and the reason; a cancelled dialog does nothing.

A button rather than a sixth select entry: a select entry would flip the visible label before the dialog opens, and a cancelled dialog leaves nothing to rebuild, so the label would stay wrong. When an image is active the select's discriminant lookup finds no option; the select gets `.placeholder("Image")` so it reads correctly in that state instead of blank.

The blocking dialog on the main thread is acceptable for an example: the window does not paint while it is open, and no animation in the workshop depends on continuous frames. The builder does the same.

### Example wiring

```rust
.on_file_drop({
    let state = state.clone();
    move |event| {
        if let FileDropEvent::Dropped { path } = event
            && let Err(e) = state.set_backdrop_image(&path)
        {
            FileDialog::error("Cannot use file as backdrop", &format!("{}: {e}", path.display()));
        }
    }
})
```

`Hovered` and `Cancelled` are ignored: a drop highlight is a nicety the canvas does not need to communicate, since the whole window is the target.

### Formats

The set of files the workshop accepts is exactly what lumina decodes. lumina-ui's `image = "0.25"` dev-dependency is unused and is deleted in this change; until then it silently widens the decoder set in example and test builds beyond what a downstream consumer of the scene gets. After deletion, `cargo tree -e features -i image` shows only lumina's explicit list, and the golden below proves decoding works on that list alone.

---

## Rollout

One commit on lumina-ui `main` after the lumina primitive lands:

1. `state.rs`: `BackdropImage`, the `Image` variant, `IMAGE_EXTENSIONS`, `set_backdrop_image`.
2. `backdrop.rs`: `image_view`.
3. `canvas.rs`: clone instead of copy in the select handler, placeholder, the Image… button and its dialog handler.
4. `examples/glass_workshop.rs`: `on_file_drop`, and the Controls list in the module doc gains "Drop an image file on the window: use it as the backdrop".
5. `Cargo.toml`: remove the `image` dev-dependency.
6. Fixture, scene, and golden (below).

About 120 lines plus the fixture.

---

## Tests

- **Golden** `glass_workshop_backdrop_image`: `scenes::glass_workshop_backdrop_image()` builds `default_scene()` and sets the backdrop to `include_bytes!` of a fixture, through the same `BackdropImage` constructor the loader uses. The fixture is a 200×150 synthetic PNG (a gradient with a few high-contrast shapes, non-4:3 so `Cover` visibly crops) at `tests/golden/fixtures/backdrop.png`. Synthetic, not a photograph: nothing personal, and edges the blur and displacement knobs can be judged against.
- **Unit tests** in `state.rs`: `set_backdrop_image` rejects an unlisted extension with `InvalidData` and never touches the signal; two loads of identical bytes leave the signal equal (hash dedupe); `BackdropImage`'s `Debug` output contains the length and not the bytes.
- **Smoke test** unchanged: the default scene still opens on the checkerboard.
- **Manual verification** with `cargo run --example glass_workshop`: open a JPEG and a WebP through the button, drop a PNG on the window, and confirm each preset over the photo. The MCP server cannot drive the native file dialog or an OS drop, so this step stays manual; the golden covers the render path.
