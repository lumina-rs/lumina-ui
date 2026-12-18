# Contributing to Lumina UI

We welcome contributions from humans, AI agents, and organizations alike. Lumina UI is designed for community ownership — clear module boundaries, strict feature gating, and well-documented conventions make it possible for independent contributors to work without stepping on each other.

## Reporting Bugs and Requesting Features

You don't need a patch to contribute. Bug reports, rendering differences, platform quirks, and feature ideas all belong in the [issue tracker](https://github.com/lumina-rs/lumina-ui/issues), and a clear report is as valuable as a fix. (Security vulnerabilities are the one exception — see [Reporting Vulnerabilities](#reporting-vulnerabilities).)

A rendering bug is only actionable if we can see it and run it. Include:

- **What you expected and what you saw.** A screenshot or short recording beats a description. An OS screenshot is fine.
- **GPU and driver** — vendor, model, and driver version. Two GPUs never agree bit-for-bit, so this decides whether we can reproduce it.
- **OS and display server** — Wayland or X11 and which compositor, or the browser and version for web builds.
- **The smallest reproduction** — an example name and the steps that trigger it, or a snippet we can paste into one.

Feature requests should say what you're building and what Lumina UI stops you from doing today. The problem is more useful to us than a proposed API.

## Feature Gating: Protecting Binary Size

Every dependency added to lumina-ui costs something. A kiosk running on a Raspberry Pi shouldn't link a system-tray library it can never show. An embedded HMI shouldn't link accessibility infrastructure that has no screen reader to talk to.

**The rule is simple: if a user hasn't opted in, they don't pay for the dependencies.**

### How Feature Gating Works

Widget *code* is not gated: every widget module always compiles, and the linker strips whatever an app doesn't call — per-widget features would gate nothing but ideology. Features gate the things the linker can't strip: dependencies and engine capability.

```toml
# Real code gates — subsystems, not widgets
overlays = []            # tooltips, dropdowns, modals + the widgets built on them
toast = ["overlays"]     # toast host and queue

# Capability features — forward the same-named engine capability
a11y = ["lumina/a11y"]           # AccessKit backend (declaring roles is always on)
clipboard = ["lumina/clipboard"] # arboard-backed copy/cut/paste
svg = ["lumina/svg"]             # resvg icon rasterization

# Profiles — widgets on a named engine footprint
desktop = ["overlays", "toast", "a11y", "ime", "svg", "app-runner", "clipboard", "default-fonts", "lumina/desktop"]
embedded = ["lumina/embedded"]
# No embedded-minimal: lumina-ui always renders text — text-free builds use
# lumina directly.
```

A lumina-ui profile always forwards the same-named lumina profile — a profile means "these widgets on that engine footprint", never widgets alone. `cargo tree --no-default-features --features embedded` must show no desktop dependencies (no arboard, rfd, tray-icon, muda, accesskit).

### When You Must Gate

- **New dependencies.** Always `optional = true`. Wire through a feature flag. Document the size cost in a comment.
- **New engine capability.** If lumina gates it, forward it under the *same feature name* (`clipboard = ["lumina/clipboard"]`) — never let widget code assume an engine feature that a profile doesn't guarantee.
- **New overlay-backed widgets.** Gate the module on `overlays` alongside select, menus, and the color swatch.
- **Platform-specific code.** Use `#[cfg(target_os = "...")]` or `#[cfg(target_arch = "...")]` and keep platform modules behind feature flags.
- **Developer tooling.** Gate behind `devtools`, `inspector`, or a new dev-only feature. Never in `default`.

### When You Don't Need to Gate

- Bug fixes to existing widgets.
- Documentation, tests, and examples.
- Internal refactors that don't add dependencies or new modules.

### Checking Your Work

```bash
# Verify the lean builds still compile warning-free
cargo check --no-default-features
cargo check --no-default-features --features embedded

# Check binary size impact (compare before/after)
cargo build --release --example widgets_demo 2>&1 | tail -1
```

If your change adds more than ~50KB to the `embedded` binary and isn't a gated dependency, it won't be merged.

## AI Contributions

AI-generated contributions are welcome and encouraged. Claude, Copilot, Cursor, Codex, custom agents — the tool doesn't matter. What matters is the output quality.

### Requirements for AI-Assisted PRs

1. **The contributor is responsible for the code.** Whether you wrote it by hand or prompted an AI, you're submitting it under your name. Review it. Understand it. Don't submit code you can't explain.

2. **Code must be clear and self-evident.** AI-generated code sometimes over-abstracts, adds unnecessary error handling, or introduces patterns that don't match the codebase. Strip it down. Match the existing style. If a function needs a paragraph comment to explain what it does, it's probably too clever.

3. **Documentation is required for public items.** `#![warn(missing_docs)]` is enforced. Every public function, struct, enum, and trait needs a doc comment. AI can help write these — just make sure they're accurate, not boilerplate.

4. **Visual tests for visual changes.** If your change affects how any widget looks, you must:
   - Add or update a visual test in `tests/visual/` that checks what the change is for: the tokens and rects on the laid-out tree, and pixels only where the frame alone can tell
   - Make sure the test fails with the change undone — a check that passes either way checks nothing
   - Run `scripts/review_renders.sh` and look at every scene it shows moved — don't just trust that the tests pass

5. **Accessibility is not optional.** Every widget needs `Role`, `label`, and keyboard support. AI tools often skip accessibility. Check for it explicitly.

### What We're Looking For

Good AI-assisted contributions tend to be:
- **Focused.** One widget, one feature, one fix. Not a sprawling refactor.
- **Well-tested.** Unit tests, visual tests, and manual verification.
- **Honest about provenance.** A `Co-Authored-By` trailer or a note in the PR description is appreciated. No need to hide it.

## Organizational & Platform Vendor Contributions

Lumina is structured so that platform vendors — Apple, Google, Microsoft, System76, KDE, or anyone else — can contribute platform-specific features without requiring consensus from every other stakeholder.

### How This Works

The feature gate system isn't just about binary size. It's a governance mechanism.

Consider a hypothetical: Apple wants to add ProMotion-aware frame pacing to Lumina, or Google wants to contribute Material You dynamic color extraction. These are valuable features, but they're platform-specific and opinionated. Without proper gating, they'd trigger endless debate about defaults, naming, and whether the feature belongs in core.

With feature gates, the conversation is straightforward:

```toml
# Apple contributes ProMotion support
promotion = ["dep:core-video-rs"]  # macOS only, opt-in

# Google contributes Material You color extraction
material-you = ["dep:monet-rs"]    # Android/desktop, opt-in

# Neither affects the other. Neither inflates the default binary.
```

### Guidelines for Platform-Specific Features

1. **Gate everything behind a feature flag.** Your feature should compile-out completely when disabled. Zero binary cost, zero compile-time cost.

2. **Don't modify shared interfaces.** Add new trait methods with default implementations, new modules, or new types. Don't change the signature of existing functions that other platforms rely on.

3. **Own your maintenance.** If you contribute `platform-foo`, you're expected to maintain it. If CI breaks on your platform feature, fix it promptly or it gets disabled.

4. **Document the platform requirements.** What OS version? What hardware? What system libraries? Put it in a doc comment on the feature flag and in the module-level docs.

5. **Test in isolation.** Your feature should have its own test suite that runs only when the feature is enabled. Don't entangle platform tests with core tests.

### The Feature Flag Contract

A feature flag in Lumina/Lumina UI is a promise:

- **Additive only.** Enabling a feature never removes functionality that existed without it.
- **No default penalty.** The default feature set compiles and runs identically whether your feature exists in the tree or not.
- **Stable when enabled.** If a feature is marked stable, its public API follows semver. Experimental features should be documented as such.

This means a downstream application can safely depend on `lumina-ui = { features = ["desktop"] }` and never be affected by the existence of features they didn't ask for — even if the feature tree grows to hundreds of platform-specific entries.

## Code Standards

All contributions must meet these requirements:

- `#![deny(unsafe_code)]` — no unsafe in the widget layer
- `#![warn(missing_docs)]` — document all public items
- All widgets support accessibility (`Role`, `label`, keyboard navigation)
- All text widgets handle IME correctly
- Tests pass: `cargo test`
- No unused code — delete it, don't comment it out

### Widget Completion Checklist

A widget is not complete until:

- [ ] AccessKit `Role` and `label` are set
- [ ] Keyboard activation works (Enter/Space as appropriate)
- [ ] Focus indicator is visible
- [ ] A visual test checks it
- [ ] Colors flow through `Theme` trait (no hardcoded values)
- [ ] IME works (for text-editing widgets)

## Security Practices

Lumina UI is the layer users interact with directly. Widgets accept user input, display external content, and handle sensitive operations like clipboard and file selection. Security here protects end users.

### No Unsafe Code

There are no exceptions in the widget layer. `#![deny(unsafe_code)]` is enforced crate-wide with no `#[allow]` overrides. If you think you need unsafe for a widget, you're looking at the wrong abstraction — push the requirement down into the Lumina engine where it can be properly isolated and audited.

### No Panics in Production Code

Panics are only acceptable in `#[test]`, `#[cfg(test)]`, test files, and `tests/`. Widget code must handle all error cases gracefully:

- **Never** use `.unwrap()` or `.expect()` in widget logic. Users trigger edge cases that developers don't anticipate — a text input can receive empty strings, a slider can receive NaN, a file picker can return a path that no longer exists.
- **Never** use `panic!()`, `todo!()`, `unimplemented!()`, or `unreachable!()` in production paths.
- Prefer `.unwrap_or_default()`, `if let`, `match`, or propagation with `?`.
- If a widget receives invalid state, render a fallback — don't crash.

### Input Validation at Widget Boundaries

Widgets are a trust boundary. User input arrives as arbitrary strings, coordinates, and key events:

- **Validate and clamp numeric inputs.** A slider value should be clamped to its range, not trusted. A font size of `f32::INFINITY` should not reach the layout engine.
- **Sanitize text content** before passing to the Lumina engine. Null bytes, control characters, and excessively long strings should be handled, not forwarded blindly.
- **Bound collection sizes.** If a widget accepts a list of items (dropdown options, table rows), document or enforce a maximum. Unbounded lists can exhaust GPU buffer capacity.

### Dependency Hygiene

All dependencies are scanned for known vulnerabilities and license compliance:

1. **New dependencies must be `optional = true`** and wired through a feature flag.
2. **Check against the RustSec advisory database** before adding — `cargo audit` must pass.
3. **No wildcard versions** — pin to a specific minor version.
4. **Justify the addition** — if the functionality can be achieved with existing deps or a few lines of code, don't add the dependency.

Run the supply chain check locally:

```bash
cargo deny check    # Advisories, licenses, bans, sources
cargo audit         # RustSec CVE database
```

### Accessibility as a Security Concern

Accessibility isn't just usability — it's a form of security for users who depend on assistive technology. A widget that doesn't announce its state to a screen reader can cause users to take unintended actions (e.g., submitting a form they can't read, clicking a button they can't identify).

Every widget must carry:
- A correct AccessKit `Role` (not just `Role::Unknown`)
- A meaningful `label` (not empty, not the widget's internal ID)
- Keyboard operability (screen reader users navigate by keyboard)

### Reporting Vulnerabilities

If you find a security issue in Lumina UI, please report it privately via GitHub Security Advisories. Do not open a public issue for security vulnerabilities.

## Getting Started

```bash
# Run tests
cargo test

# Run every test, the visual ones included
cargo test --features testing

# Every scene your branch moved, beside its render at the merge-base
scripts/review_renders.sh

# Check that minimal builds compile
cargo check --no-default-features --features embedded

# Run the demo
cargo run --example widgets_demo
```

You don't need to edit `CHANGELOG.md` in your PR (concurrent PRs conflict on it); summarize any user-visible change in your PR description and a maintainer will update `## [Unreleased]` on merge.

## License

By contributing, you agree that your contributions will be dual-licensed under MIT and Apache 2.0, at the user's option.
