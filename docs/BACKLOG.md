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

### Verify Linux typography on X11 and Wayland

Check the Inter UI with Glow at 100%, 125%, and 150% display scaling.
Verify that the default uses the GNOME or Plasma font setting and that a saved
font size override takes precedence.
Capture the welcome dialog and the populated Working Tree at the 1100 × 700
minimum size in both themes. Check text clarity and clipping in the toolbar,
Changes list, and commit panel.

**Status:** Not started

## UI — Diff view

### Hide **External Diff** header button until an external diff tool is configured

**Problem:** The diff panel file header always paints an **External Diff** control
(icon + label) in `file_header` (`src/ui/diff_view/header.rs`), disabled with
“Configure an external diff tool in Preferences” when
`Preferences::external_diff_tool` has an empty **Command** (`is_configured()` in
`src/preferences.rs`). That adds chrome when Settings → **External Tools** is still
default/empty and does not match the Working Tree file context menu, which only
shows **Open in External Diff Tool** when `diff_configured` is true
(`src/ui/changes/menu.rs`). SmartGit shows the external-diff affordance only
when a tool is set (screenshot 2026-12-04).

**Goal:**

- Render the **External Diff** header button only when
  `external_diff_tool.is_configured()`; keep enable/disable for busy state and
  missing repository as today.
- Optionally apply the same rule to **External Merge** on conflicted files
  (`external_merge_tool.is_configured()`), which is already conditional on
  `conflicted` but still visible disabled when unconfigured.
- Update `src/ui/diff_view/tests.rs`
  (`external_tool_buttons_render_in_file_header_in_both_themes`) to cover
  configured vs unconfigured headers.

**Likely touch points:** `src/ui/diff_view.rs` (`external_diff_reason` /
`external_merge_reason`), `src/ui/diff_view/header.rs` (`file_header`,
`header_tool_button`), `src/preferences.rs` (`ExternalTool::is_configured`),
`src/ui/changes/menu.rs` (parity reference).

**Status:** Not started
