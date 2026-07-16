# Form Demo — browser harness

The [form demo](../form_demo.rs) served in a browser via [trunk], running
through the app runner's wasm path: the runner creates the canvas, drives
winit, and owns the web text-input driver (IME composition, soft keyboards,
clipboard, keyboard avoidance).

## Running

The wasm build bundles a CJK font so IME input actually renders (the
`default-fonts` feature only bundles Inter, and there's no system font
directory to fall back to in a browser). Fetch it once — it's git-ignored
at 16 MB:

```bash
mkdir -p assets
curl -sL -o assets/NotoSansSC-Regular.otf \
  "https://github.com/notofonts/noto-cjk/raw/main/Sans/OTF/SimplifiedChinese/NotoSansCJKsc-Regular.otf"
```

Noto Sans CJK SC is licensed under the [SIL Open Font License 1.1][ofl].

Then:

```bash
trunk serve --release
```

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
[ofl]: https://openfontlicense.org
