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
  Crates.io has **eframe 0.38.0**, but neither **0.37** nor **0.38** documents
  `viewport_winit_window` on docs.rs. [emilk/egui#8890](https://github.com/emilk/egui/pull/8890)
  is still **open** (not merged).
- `winit` comes from `rust-windowing/winit` at `39c4009`
  ([rust-windowing/winit#4694](https://github.com/rust-windowing/winit/pull/4694)),
  a 0.30 backport of the Windows mixed-DPI drag fix. Crates.io **winit 0.30.13**
  does not include it; [#4694](https://github.com/rust-windowing/winit/pull/4694)
  is still **open** (mergeable, CI unstable). The same class of fix is on master
  ([#4341](https://github.com/rust-windowing/winit/pull/4341)) and in
  `0.31.0-beta`, which `eframe` 0.37 does not support.

**Last checked (2026-12-08):** `[patch.crates-io]` remains in `Cargo.toml`.
`Cargo.lock` still pulls `eframe` / `egui_extras` from `quazardous/egui@5a5cc7f`
and `winit@39c4009`. Six call sites use `eframe::viewport_winit_window`
(native window helpers, branches dialog, tool output, settings tabs). **Patches
cannot be removed yet.**

**Goal:** When each fix ships in an official release that this app can depend
on, delete that `[patch.crates-io]` entry and use the crates.io crate. Drop the
egui fork only once `viewport_winit_window` (or an equivalent child-viewport
handle) is in the `eframe` version we take. Drop the winit pin only once the
mixed-DPI drag fix is in the `winit` 0.30 line `eframe` requires, or once
`eframe` itself moves to a `winit` that already has it. The two can land
separately.

**Likely touch points:** `Cargo.toml` `[patch.crates-io]`, `Cargo.lock`,
call sites of `eframe::viewport_winit_window` (`src/native_window_linux.rs`,
`src/native_window.rs`, `src/ui/branches.rs`, `src/ui/tool_output.rs`,
`src/ui/repository_dialogs/settings_tabs.rs`).

**Status:** Not started (blocked on upstream releases / merges)

### Review newer crate versions (harfrust, skrifa, wgpu, windows-sys)

**Problem:** Recent dependency resolution pins versions with newer releases on
crates.io. `cargo` / `cargo-outdated` (or equivalent lock refresh) reported:

| Crate | Locked | Latest (noted) |
|-------|--------|----------------|
| `harfrust` | 0.15.0 | 0.16.2 |
| `skrifa` | 0.49.0 | 0.50.0 |
| `wgpu` | 30.0.2 | 31.0.1 |
| `windows-sys` | 0.61.2 | 0.101.0 |

Direct pins live in `Cargo.toml` (`harfrust`, `skrifa`, `wgpu` with `metal`,
`windows-sys` Win32 features). `eframe` 0.37 and the egui fork also constrain
`wgpu` / transitive `windows-sys` lines in the lockfile. Bumping without a plan
risks breaking graphics, font shaping, or Windows native window code.

**Goal:** Audit each upgrade path: read changelogs, check `eframe`/`egui-wgpu`
compatibility for **wgpu 31**, run full CI (`fmt`, `clippy`, tests) and manual
smoke on macOS, Windows, and Linux/Wayland. Prefer incremental bumps (harfrust
0.16, skrifa 0.50) when semver allows; treat **windows-sys** 0.101 as a separate
decision (feature set, duplicate versions in the lockfile). Document blockers
(e.g. wait for official eframe + wgpu 31) in this backlog item or close when
merged.

**Likely touch points:** `Cargo.toml`, `Cargo.lock`, `src/theme.rs` /
font/shaping call sites using `harfrust`/`skrifa`, `src/native_window.rs` and
Windows helpers using `windows-sys`, GPU/backend tests.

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

### Author avatars: initial glyph not optically centered in the circle

**Problem:** Colored author initials (Journal **Author** column when **Author
Avatar** is on, and the large square initial in commit metadata) are painted with
`Painter::text` and `Align2::CENTER_CENTER` (`src/ui/journal/columns.rs` `avatar`,
`src/ui/journal/commit_files.rs`). Some glyphs—notably Cyrillic such as **Д**—sit
low in the circle while Latin letters like **A** look fine (screenshot 2026-12-08).
Likely font metrics / baseline vs geometric center at small sizes (9 px in the
journal, `COMMIT_AVATAR_FONT_SIZE` in details).

**Goal:** Center initials optically in both avatar styles (14 px journal dot and
commit-detail badge) for Latin, Cyrillic, and common scripts:

- Use galley/`layout_job` with measured bounds and offset, or nudge Y using
  `FontId`/`text` ascent from egui, instead of raw `Painter::text` center only.
- Reuse one helper (`author_initial`, `draw_avatar`) for journal + commit metadata.
- Visual check in light/dark themes; optional kittest snapshot with Cyrillic author
  names in `src/ui/journal/tests/`.

**Likely touch points:** `src/ui/journal/columns.rs`, `src/ui/journal/commit_files.rs`,
`src/theme.rs` (`COMMIT_AVATAR_FONT_SIZE`), font stack in `install_fonts`.

**Status:** Not started

### Changes list: basename under directory groups (no repeated path)

**Problem:** With **group by directory** enabled (`changes_group_directories` in
`src/ui/changes/rows.rs`), folder headers show the directory (e.g.
`crates/nafta-app/src`), but child rows still paint the **full repository path**
in the Name column (`change.path` in `src/ui/changes/table.rs`). The path is
duplicated and wastes horizontal space compared with SmartGit (screenshot
2026-12-08). Nested folders (e.g. `crates/nafta-app/src/strings` with
`algorithms.rs` inside) should show only the file segment under each header.

**Goal:** When directory grouping is on and a file row sits under an expanded
`ChangeRow::Directory` header, display **basename only** (or the path relative to
that group directory). Tooltips and copy-path actions keep the full path;
renames still show `source → dest` sensibly (strip common prefix or show
relative segments). Ungrouped list and **Repository root** group behave as today.
Align file name column with folder header layout (`paint_directory_header`,
`directory_groups_start_left_of_files_and_collapse` in `src/ui/changes/tests.rs`).

**Likely touch points:** `src/ui/changes/rows.rs` (`directory_key`, row building),
`src/ui/changes/table.rs` (name cell), `src/ui/changes/submodule.rs` /
`tracked.rs` if grouped paths repeat there; `src/ui/changes/header.rs` (group
toggle); tests in `src/ui/changes/tests.rs`.

**Status:** Not started

## Repository — background status

### Git failures on automatic refresh: log only, no error modal

**Problem:** Background repository status updates (working-tree poll in
`check_working_tree` / `poll_working_tree`, ~2s interval) call
`working_tree_error` on Git failures. That sets `workspace.error` and
`workspace.working_tree.error` with messages such as **Automatic refresh failed…**
(`src/app/working_tree.rs`). `collect_errors` queues them for the **Attention
required** modal (`src/app/errors.rs`, `src/ui/error_dialog.rs`). Users see
repeated or frequent error windows for transient Git issues (permissions, dubious
ownership, missing `.git`, network-ish fs errors) while the UI is idle. Tracking
failures are partly quieter (badge/tooltip); working-tree automatic refresh is not.

**Goal:** For **non-explicit** (automatic) background status refresh only:

- Do **not** set `workspace.error` or enqueue UI error dialogs.
- Emit structured log events instead (`logging::emit` — `Category::Git` or job,
  repository path, first line of stderr, `Outcome::Err`), at a sensible level
  (warn/error) without spamming duplicate lines every poll tick.
- Retain last error on the repo for optional status-bar hint / red list icon
  (see related UX if added later); optional mute until explicit **Refresh**.

**Explicit** user actions (**View → Refresh**, toolbar refresh, opening a repo
after fix) may still surface modals or inline errors as today.

**Likely touch points:** `src/app/working_tree.rs` (`working_tree_error`, distinguish
`explicit` / `refresh_requested`), `src/app/errors.rs` (`collect_errors` — exclude
or tag automatic working-tree diagnostics), `src/logging.rs`, related paths in
`src/app/tracking.rs` if they still modalize background fetch; tests in
`src/app/working_tree/tests.rs`, `src/app/tests/session.rs`.

**Status:** Not started
