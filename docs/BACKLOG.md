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

## Repository

### Finish Repository → Settings… beyond User identity

**Problem:** `Repository → Settings…` already opens “Edit the repository
settings” with tabs User, Fetch and Pull, Push, Signing, and Encoding. Only
**User** loads and saves real Git identity (`user.name` / `user.email`). The
other four tabs are disabled placeholders with hardcoded controls, so OK cannot
persist pull strategy, prune, submodule fetch/update/init, push submodule
handling, GPG signing, or text encoding.

**Goal:** Make every tab editable against local repository Git config (and any
SannyGit-owned preferences the option requires), load current values when the
dialog opens, and save changes on OK. Match the existing dialog layout:

- **Fetch and Pull:** merge vs rebase; prune obsolete remote-tracked branches;
  always fetch submodule commits/tags/branches; update registered submodules;
  initialize new submodules.
- **Push:** submodule handling when the commit references an unpushed submodule
  commit (ignore / abort / push first).
- **Signing:** GPG program, signing key, sign all commits.
- **Encoding:** text file encoding (including system default).

**Likely touch points:** `src/ui/repository_dialogs/search_settings.rs`
(`settings_dialog`), `src/repository/git_config.rs` (`Settings`),
`Job::LoadSettings` / `Job::SaveSettings` and their runners, related i18n
strings, `docs/ui-testing/repository-settings.md`.

**Status:** Not started

## UI

### Audit inconsistent text-selection colors

**Problem:** Selected text is blue in some places and not in others. Theme
wiring already sets `visuals.selection.bg_fill` from `palette.selection`
(gray in dark, pale blue in light) and `selection.stroke` from `accent`, but
surfaces diverge: TextEdit / label selection, diff and conflict fragment
highlights, list row selection (`selectable_row*`), and local overrides such
as the remotes table greying `selection.bg_fill`. Without a pass it is unclear
which are intentional (row vs caret selection) and which are leftover egui or
per-widget defaults.

**Goal:** Inventory every place that paints text or range selection, note where
the highlight is blue vs gray/neutral vs accent, decide one consistent rule per
kind (caret/range in editors, list/table row, diff fragment), and either align
the outliers or document the intentional exceptions.

**Likely touch points:** `src/theme.rs` (`configure_style`, `Palette::selection`),
`src/ui/controls/mod.rs` (`selectable_row*`), `src/ui/diff_view/text_selection.rs`,
`src/ui/diff_view/fragment.rs`, conflict/comparison editors, TextEdit call
sites, `src/ui/ref_management/remote_editor.rs` selection override.

**Status:** Not started

### Fix About window frame and size on Ubuntu 26

**Problem:** On Ubuntu 26, Help → About SannyGit opens with a broken native
frame and wrong window size. The client area clips the footer (OK button and
bottom padding are cut off), and the decoration/border looks incorrect for a
non-resizable dialog. The viewport is fixed at `620×305` with decorations on
and minimize/maximize disabled in code, so the mismatch is likely Linux
window-manager / DPI / client-vs-outer sizing rather than content layout alone.

**Goal:** On Ubuntu 26 (and other Linux desktops if they share the bug), About
should open at a size that fully shows branding, details, copyright, and OK,
with a correct dialog frame and no clipped chrome. Prefer fixing sizing against
outer/client metrics or content measurement over hard-coding a larger guess that
breaks other platforms. If native decorations stay wrong on Linux, consider
using the `bevel-window` crate for the dialog frame instead of relying on the
WM chrome alone.

**Likely touch points:** `src/ui/about.rs` (`SIZE`, `ViewportBuilder`,
`contents`), `src/theme.rs` (`native_viewport`), `src/native_window_linux.rs`,
`Cargo.toml` (possible `bevel-window` dependency), `docs/ui-testing/help-about.md`.

**Status:** Not started

### Make dialog headers span the full dialog width

**Problem:** On some dialogs the header band stops short of the right edge, leaving
a visible strip of the dialog background beside the title/description/icon.
Merge and Rebase show it clearly: the commit list and footer fill the width, but
`header_with_icon` does not. Other dialogs that reuse the same header helper may
share the gap.

**Goal:** Header fill should reach both edges of the dialog content area (same
width as the body/footer below), with no leftover side strip, on Merge, Rebase,
and any other call site of the shared header.

**Likely touch points:** `src/ui/controls/dialog_style.rs` (`header`,
`header_with_icon`, `header_with_icon_and_gap`, `DialogScaffold`),
`src/ui/merge.rs`.

**Status:** Not started
