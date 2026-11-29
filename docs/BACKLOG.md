# Backlog

Ideas and polish items that are not yet ordered in `ROADMAP.md`. Each entry
should be small enough to pick up without re-scoping the roadmap.

## Dependencies

### Drop the egui and winit git patches

**Problem:** `Cargo.toml` replaces crates.io builds with two unmerged upstream
fixes. Neither is in a release `eframe` 0.37 can use.

- `eframe` and `egui_extras` come from `quazardous/egui` at `5a5cc7f`
  ([emilk/egui#8890](https://github.com/emilk/egui/pull/8890)). Official
  `eframe` only exposes the root window (`Frame::winit_window`, since 0.34.3).
  Child viewports need `eframe::viewport_winit_window`, which that PR adds.
  Latest release is 0.37.0 (2026-10-15); the PR is still open.
- `winit` comes from `rust-windowing/winit` at `39c4009`
  ([rust-windowing/winit#4694](https://github.com/rust-windowing/winit/pull/4694)),
  a 0.30 backport of the Windows mixed-DPI drag fix. Stable 0.30.13 does not
  include it. The same class of fix is on master
  ([#4341](https://github.com/rust-windowing/winit/pull/4341)) and in
  `0.31.0-beta`, which `eframe` 0.37 does not support.

**Goal:** When each fix ships in an official release that this app can depend
on, delete that `[patch.crates-io]` entry and use the crates.io crate. Drop the
egui fork only once `viewport_winit_window` (or an equivalent child-viewport
handle) is in the `eframe` version we take. Drop the winit pin only once the
mixed-DPI drag fix is in the `winit` 0.30 line `eframe` requires, or once
`eframe` itself moves to a `winit` that already has it. The two can land
separately.

**Likely touch points:** `Cargo.toml` `[patch.crates-io]`, `Cargo.lock`,
call sites of `eframe::viewport_winit_window` (`src/native_window_linux.rs`,
`src/ui/branches.rs`).

**Status:** Not started

## Platform — macOS

### Menu bar stays in the previous language after locale change

**Problem:** On macOS the system menu bar is built once at startup via
`NativeMenu::new`, with titles and item labels taken from `Menu::title()` /
`MenuItem::label()` at that moment. Changing **Settings → General → Language**
updates the in-window UI (`i18n::activate` each frame) but the AppKit menu bar
and its submenus keep the old locale until the app restarts. Non-macOS builds use
the egui `MenuBar` in `src/ui/toolbar.rs`, which re-translates every frame.

**Goal:** After the user switches language (and when preferences load a non-default
locale at startup), refresh native menu titles and item strings to match the active
locale without requiring a restart. Preserve menu structure, shortcuts, enabled
state, and winit’s application menu integration.

**Likely touch points:** `src/native_menu.rs` (`NativeMenu::new`, stored
`NSMenuItem` handles), `src/menu.rs` (`title_key` / `label_key`), `src/app.rs`
(native menu init, `update_enabled` — add `update_labels` or rebuild), language
apply path in settings / `preferences` persistence; optional macOS-only test or
manual test note in AGENTS.md.

**Status:** Not started
