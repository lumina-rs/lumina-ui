# Security Policy

## Reporting a Vulnerability

Report privately through [GitHub Security Advisories](https://github.com/lumina-rs/lumina-ui/security/advisories/new) — the **Report a vulnerability** button on the Security tab. Please don't open a public issue for a security problem.

Include what you'd want if you were fixing it: what happens, the smallest input or sequence that triggers it, and what you think the impact is. A proof of concept helps and is never required.

This is a small project, so expect a person rather than a process: an acknowledgement within a few days, and an honest answer about severity and timing rather than a promised SLA. If a report turns out to be a plain bug, it moves to the public tracker with credit.

## What Counts

Lumina UI is the layer end users touch, and widgets are a trust boundary — they accept arbitrary strings, coordinates and key events, and with the relevant features they reach the clipboard, file dialogs and IME. Treat as a vulnerability:

- **Input that escapes widget validation** and reaches the engine unclamped — a size, index or length that a user can drive out of range through ordinary interaction.
- **A widget that can be driven into a panic.** Users find edge cases developers don't; a panic here takes down the host application.
- **Clipboard, file dialog and IME handling** — content that came from another application or another user, and paths that may no longer exist or may point somewhere unexpected.
- **Anything that causes a user to act on false information.** A widget that reports the wrong state to a screen reader can lead someone to submit or confirm something they could not read; we treat that as a security problem, not just a usability one.

Reports that don't count: a widget misused against its documented contract from your own code, and styling or layout that is merely wrong.

## Supported Versions

Pre-1.0 and unreleased. Fixes land on `main`; there are no maintained release branches to backport to.
