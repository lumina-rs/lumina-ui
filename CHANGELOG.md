# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-17

### Added
- Reactive widget toolkit built on `lumina-engine` (`#![forbid(unsafe_code)]`, panic-free library lints, AccessKit + web ARIA accessibility, full IME support).
- Core interactive widgets: buttons, toggles, checkboxes, radios, sliders, text inputs, multiline text areas, password fields, number inputs, color pickers/swatches, selects, tabs, segmented controls, progress indicators, spinners, alerts, badges, breadcrumbs, disclosure groups, lists, virtualized lists, trees, tables, split views, scroll views, toolbars, status bars, menus, menu bars, drag-and-drop, rotatable wrappers, and rich labels.
- Touch text-selection handles, magnifier loupe, and floating edit toolbar gated on touch input.
- Overlay and navigation stack: modals, sheets, drawers, fullscreen covers, popovers, tooltips, context menus, toast host, and animated `NavigationStack` transitions with gesture dismissal.
- Theme system with design tokens (`ThemeColors`, `SpacingScale`, `RadiusScale`, `TextTier`, `ControlSize`), live system preference following, JSON/TOML theme configs (`serde`), and built-in themes (Default, Glass, Frosted, Obsidian, Solstice, Ember, Aqua, Vista, Win11, Breeze, Adwaita, High Contrast).
- Cross-platform `App` runner supporting desktop (including native macOS App menu via `muda`), WASM/WebGPU, headless scripted capture (`headless` feature), and live DevTools/MCP inspection (`devtools` feature).
