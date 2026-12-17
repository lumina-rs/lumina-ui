# Form Demo (Android)

Gradle-free `NativeActivity` APK harness for `lumina-ui`'s `form_demo`, built with `cargo-apk`. Uses the exact same `form_demo::scene` as desktop and `form_demo_web`, driven by `AppBuilder::run_android`.

## Prerequisites

- Android SDK (`ANDROID_HOME`) with platform 35 and build-tools, plus NDK (`ANDROID_NDK_ROOT`, or `ndk/` inside `ANDROID_HOME`)
- `rustup target add aarch64-linux-android`
- `cargo install cargo-apk`
- A physical device or emulator running Android API 26+ with USB debugging enabled (`adb devices`)

## Build & Run

```bash
cd examples/form_demo_android

# 16 KB-page devices (Pixel 9+, Android 15+) reject 4 KB-aligned ELF segments.
# NDK r28+ links with 16 KB alignment by default; NDK r27 and older require
# this flag. Pass it via RUSTFLAGS rather than a package-local .cargo/config.toml
# because cargo-apk 0.10 seeds CARGO_ENCODED_RUSTFLAGS from RUSTFLAGS and
# mis-resolves target dirs when a local cargo config is present.
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"

cargo apk run --target aarch64-linux-android --release
adb logcat -s LuminaFormDemo
```

### GPU Backend Fallback

`Cargo.toml` enables `lumina`'s `vulkan` backend by default. For older devices without working Vulkan 1.1 drivers, swap `features = ["vulkan"]` for `features = ["gles"]` on the `lumina` dependency.

## Current Scope

- Native Vulkan rendering at Android DPI with edge-to-edge `WindowInsets` (`systemBars`, `displayCutout`, and soft-keyboard `ime` occlusion)
- Soft keyboard and IME text entry (`AndroidIme` built on `android-text-input`: content types, autocorrect, glide typing, composition, caret-rect anchoring, and keyboard avoidance)
- Touch scrolling, tap focus, theme dropdown, and touch text-selection handles, magnifier loupe, and floating Cut/Copy/Paste/Select All toolbar
- Surface lifecycle (`suspended()` → `Renderer::release_surface()`, re-entrant `resumed()` → `Renderer::resume_window()`)

## Manual Lifecycle Verification Script

Verify surface release/resume and rotation deterministically on hardware:

1. Launch the app (`cargo apk run ...`) and confirm the form renders crisply at native DPI.
2. Scroll down, open the Theme dropdown to switch themes, and long-press a word in `Notes` to verify touch selection handles, magnifier loupe, and edit toolbar.
3. Press **Home** (`adb shell input keyevent KEYCODE_HOME`) to trigger `suspended()` / `release_surface()`.
4. Relaunch from Recents or the launcher (`adb shell monkey -p org.lumina.formdemo 1`) and confirm the UI resumes intact (same theme, scroll position, and text state — no blank frame or crash).
5. Rotate to landscape and back to portrait, confirming responsive layout reflows cleanly.
6. Press **Home** and relaunch a second time to verify repeated suspend/resume cycles.
