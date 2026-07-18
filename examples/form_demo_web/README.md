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

- Typing, IME composition (e.g. pinyin → hanzi), preedit rendering
- Selection: Shift+arrows, word/line variants per platform conventions
- Clipboard: Cmd/Ctrl+C/X/V against the system clipboard
- Content types: the email field's keyboard on a phone, enter-key labels
- Keyboard avoidance: focus the bottom field on a phone — it scrolls clear
  of the on-screen keyboard

[trunk]: https://trunkrs.dev
