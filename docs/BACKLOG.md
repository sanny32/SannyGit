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

## UI

### Honor WindowButtons in Wayland window decorations

**Problem:** About requests that Minimize and Maximize be disabled, but winit
ignores `WindowButtons` on Wayland. The Adwaita frame still shows both buttons
on Ubuntu GNOME Wayland.

**Goal:** About shows only Close in its title bar. The main window keeps its
usual controls. Verify both windows on Ubuntu GNOME Wayland.

**Options:** Patch the pinned winit to honor `WindowButtons` in its client-side
frame, or wait for upstream support in a version compatible with eframe.

**Status:** Not started

## UI — Commit panel

### Show staged files when the index is updated outside SannyGit

**Problem:** Staging with `git add`, `git restore --staged`, or another Git client
updates the repository index on disk, but the **Commit** panel can still show
**0 staged** or a stale count until the user hits **Refresh** (F5). The header
only counts `workspace.changes` rows with `staged == true`
(`src/ui/commit_panel.rs`), populated from `git status` in `src/git/status.rs`.
There is no list of paths in the commit panel—only the message editor and the
**N staged** label—so it is unclear what will be committed when staging happens
outside the app. In-app staging can auto-switch the Changes scope via
`staged_only_after_staging` (`src/preferences.rs`); external staging does not
trigger the same refresh/scope behavior (`src/app/working_tree/apply.rs` vs
`src/app/snapshot.rs`).

**Goal:**

- Detect external index/worktree changes (refresh on window focus, periodic poll
  when idle, or `.git/index` mtime) and reload status so staged flags and
  **N staged** match Git immediately.
- In the **Commit** panel, display staged contents for commit (compact path list
  or shared control with the Changes **staged** section) when **Staged only**
  mode is selected; keep **Commit** / amend enablement aligned with real index
  state.
- Optional: mirror in-app UX after external `git add` (e.g. offer **Only staged**
  scope or select first staged file) without fighting an explicit user scope.
- Regression test: dedicated test repo, `git add` via CLI, assert commit panel
  count (and list when implemented) after refresh without using SannyGit stage.

**Likely touch points:** `src/ui/commit_panel.rs`, `src/app/working_tree.rs`
(automatic refresh, `refresh_working_tree`), `src/git/status.rs`,
`src/app/snapshot.rs`, `src/ui/changes/*` (staged grouping), `src/preferences.rs`
(`staged_only_after_staging`, `ChangesScope`), `src/app/tests/` or working-tree
tests.

**Status:** Not started