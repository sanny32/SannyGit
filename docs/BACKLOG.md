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

### Directory group headers: checkbox to stage all files in folder

**Problem:** With **Group by Directory** (`changes_group_directories`), folder rows
use `paint_directory_header` — chevron, folder icon, and label only
(`src/ui/changes/rows.rs`, `src/ui/changes/table.rs`). File rows have a **Staged**
checkbox column for per-file index updates; directory headers do not. Clicking a
folder row selects its files in the list but does not stage them. **Select
Directory** in the context menu exists; there is no inline bulk-stage control
like SmartGit folder checkboxes.

**Goal:** In the **Staged** column (or aligned with file checkboxes), show a
checkbox on each `ChangeRow::Directory` header when grouping is enabled:

- Checked when all stageable files under that folder (respecting current filter
  scope: All / Staged / Unstaged, submodule scope) are staged; indeterminate when
  only some are staged; disabled when nothing can be toggled (conflicts, busy,
  blocked reads).
- Toggle stages or unstages every applicable file in the folder (same rules as
  per-file `set_staged` / `set_selected_staged`, including merge/conflict
  constraints). Chevron click still expands/collapses; checkbox click does not
  change selection unless needed for UX consistency.

**Likely touch points:** `src/ui/changes/table.rs` (directory row branch),
`src/ui/changes/rows.rs` (`paint_directory_header` or separate checkbox hit target),
`src/app/commit_actions.rs` (`staging_allowed`, batch stage), existing
`select_directory_for` / `FileAction::SelectDirectory` logic in
`src/ui/changes/menu.rs`; tests in `src/ui/changes/tests.rs` (grouped table,
staging).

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
