//! Stable CI regression replay for `fuzz/corpus/fuzz_markdown_and_theme/`.

#![cfg(not(target_arch = "wasm32"))]

use std::path::Path;

use lumina_ui::ThemeConfig;
use lumina_ui::widgets::markdown;

#[test]
fn replay_markdown_and_theme_corpus() {
    let corpus_dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/corpus/fuzz_markdown_and_theme");
    if !corpus_dir.exists() {
        // Excluded from published crates.io tarballs.
        return;
    }

    let mut replayed = 0usize;
    for entry in std::fs::read_dir(&corpus_dir).expect("read fuzz corpus dir") {
        let path = entry.expect("dir entry").path();
        if path.is_file() {
            let bytes = std::fs::read(&path).expect("read corpus file");
            let text = String::from_utf8_lossy(&bytes);
            let _ = markdown(text.as_ref()).build();
            let _ = ThemeConfig::from_toml(text.as_ref());
            let _ = ThemeConfig::from_json(text.as_ref());
            replayed += 1;
        }
    }
    assert!(
        replayed > 0,
        "expected at least one seed in {}",
        corpus_dir.display()
    );
}
