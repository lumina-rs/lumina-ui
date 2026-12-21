#![no_main]

use libfuzzer_sys::fuzz_target;
use lumina_ui::ThemeConfig;
use lumina_ui::widgets::markdown;

fuzz_target!(|data: &[u8]| {
    // Cap input length to keep quadratic markdown/table worst-cases within
    // libFuzzer's per-input timeout while still exploring deep nesting.
    if data.len() > 64 * 1024 {
        return;
    }
    let text = String::from_utf8_lossy(data);
    let _ = markdown(text.as_ref()).build();
    let _ = ThemeConfig::from_toml(text.as_ref());
    let _ = ThemeConfig::from_json(text.as_ref());
});
