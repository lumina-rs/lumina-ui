# Form Demo — browser harness

The [form demo](../form_demo.rs) served in a browser via [trunk], running
through the app runner's wasm path: the runner creates the canvas, drives
winit, and owns the web text-input driver (IME composition, soft keyboards,
clipboard, keyboard avoidance).

## Running

```bash
trunk serve --release
```

No font downloads: the demo enables lumina's on-demand font fallback
(`renderer.enable_font_fallback()`), so CJK — or any script — fetches its
Noto slice from Google Fonts the first time a glyph is missing and swaps
in, webfont-style. The `default-fonts` feature only bundles Inter, and a
browser has no system font directory; fallback is what makes IME input
render without shipping a 16 MB CJK font in the binary.

and open the printed URL. `--release` matters: debug wasm is enormous and
slow.

## What to exercise

- Touch scrolling: swipe vertically anywhere on the page (and inside the multi-line Notes field)
- Touch text selection & magnifier: switch across all built-in themes from the header theme picker (Lollipop + Round 1.5× loupe on Frosted/Obsidian/Aqua/Glass; Teardrop + Bar 1.25× loupe on Ember/Solstice/Vista/Windows 11/Breeze), double-tap or long-press words, drag handles, and test Cut/Copy/Paste/Select All
- Password isolation: try selecting the Password field (Cut/Copy are omitted; toggle reveal to inspect)
- Typing, IME composition (e.g. pinyin → hanzi), preedit rendering
- Selection: Shift+arrows, word/line variants per platform conventions
- Clipboard: Cmd/Ctrl+C/X/V against the system clipboard
- Content types: email, password, numeric (`Seats`), and multiline (`Notes`) keyboards
- Keyboard avoidance: focus the bottom field on a phone — the `page()` scroll container pads by safe-area insets and reveals the focused field clear of the on-screen keyboard

[trunk]: https://trunkrs.dev
