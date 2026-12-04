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

## UI — Linux (platform)

### Base UI font too small on Linux

**Problem:** On Linux the main UI uses a fixed **12 px** body size from
`theme::ui_font_size()` (same hard-coded value as Windows; only macOS reads the
system font size). Menu bar, toolbar, panel headers, status bar, and dialogs
(e.g. **Add existing or create new repository** on first launch) look
noticeably smaller than typical GTK/Qt desktop apps at common DPI/scaling
(screenshot 2026-12-04). There is no preference to scale UI text; everything
inherits `TextStyle::Body` from that constant in `ThemeChoice::configure_style`.

**Goal:** Match readable Linux desktop defaults:

- Derive default body size from toolkit/display (e.g. `winit`/scale factor,
  `GDK_SCALE`, or documented baseline **13–14 px** at 1×) without breaking
  Windows/macOS.
- Optionally respect system “text scaling” / accessibility where available.
- Re-check dense layouts (toolbar, changes list, commit panel) after bumping
  base size; adjust only if clipping appears.

**Likely touch points:** `src/theme.rs` (`ui_font_size`, `configure_style`,
`CONTROL_HEIGHT`), `src/main.rs` (DPI / viewport), `src/preferences.rs` if a
user-facing scale factor is added later; visual pass on Wayland and X11.

**Status:** Not started

### Font rendering quality poor on Linux (Glow / FreeType)

**Problem:** UI text on Linux looks thin, blurry, or poorly hinted compared to
Windows and macOS (screenshot 2026-12-04 — welcome state, same build). Linux
uses **Glow** (`eframe::Renderer::Glow` in `src/main.rs`) with bundled
**Source Sans 3** and global `Visuals::text_options` (`font_hinting = true`,
`subpixel_binning = false` in `theme.rs`). Hinting is tuned for “smooth” small
text on Source Sans; Inter subpixel tweaks apply only when Inter is primary
(Windows). No Linux-specific font or raster settings.

**Goal:** Improve legibility on common distros (X11 + Wayland, fractional scaling):

- Tune `FontData::tweak` (hinting, gamma, subpixel) for Linux or select a UI
  font that rasterizes better with Glow/FreeType.
- Revisit `subpixel_binning` / `font_hinting` per platform; validate RGB
  subpixel where safe vs grayscale on Wayland.
- Compare with a Wgpu path if ROADMAP allows, without regressing Windows.
- Screenshot or kittest baseline on Linux CI / manual matrix.

**Likely touch points:** `src/theme.rs` (`install_fonts`, `font_definitions`,
`configure_style` text options), `src/main.rs` renderer choice,
`assets/fonts/`, `native_window_linux.rs` (scale/DPI); egui/epaint docs for
FreeType on Linux.

**Status:** Not started
