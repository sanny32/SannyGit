# Backlog

Ideas and polish items that are not yet ordered in `ROADMAP.md`. Each entry
should be small enough to pick up without re-scoping the roadmap.

## Dependencies

### Drop the egui and winit git patches

**Problem:** `Cargo.toml` replaces crates.io builds with two unmerged upstream
fixes. Neither is in a release `eframe` 0.37 can use.

- `eframe` and `egui_extras` come from `quazardous/egui` at `5a5cc7f`
  ([emilk/egui#8890](https://github.com/emilk/egui/pull/8890)). Child viewports
  need `eframe::viewport_winit_window`, which that PR adds, to parent native
  dialogs and to resolve an `HWND` / Wayland toplevel by `ViewportId` from
  `Context` alone. Official crates through **eframe 0.38.1** still have no
  `viewport_winit_window` on docs.rs; [#8889](https://github.com/emilk/egui/issues/8889)
  and [#8890](https://github.com/emilk/egui/pull/8890) remain **open** (not
  merged). **eframe 0.38.1** only rephrases `Frame::winit_window` as the window
  of the active viewport's `Frame`; that does not replace lookup of another
  viewport by id.
- `winit` comes from `rust-windowing/winit` at `39c4009`
  ([rust-windowing/winit#4694](https://github.com/rust-windowing/winit/pull/4694)),
  a 0.30 backport of the Windows mixed-DPI drag fix. Crates.io **winit 0.30.13**
  (latest on the 0.30 line; no 0.30.14) still uses the pre-fix `WM_DPICHANGED`
  path while dragging. [#4694](https://github.com/rust-windowing/winit/pull/4694)
  is still **open** (not merged). The same class of fix **is** on **master**
  ([#4341](https://github.com/rust-windowing/winit/pull/4341), merged) and in
  **0.31.0-beta.5**; **eframe 0.37** / **0.38** still depend on **winit 0.30.13**.

**Last checked (2026-12-18):** `[patch.crates-io]` remains in `Cargo.toml`.
`Cargo.lock` still pulls `eframe` / `egui_extras` from `quazardous/egui@5a5cc7f`
and `winit@39c4009`. Six call sites use `eframe::viewport_winit_window`
(native window helpers, branches dialog, tool output, settings tabs). **Patches
cannot be removed yet** (upstream has not shipped either fix on the release lines
this app can use).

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

### Fix remote branch list after pull

**Problem:** The remote branches list is displayed incorrectly after pulling.

**Goal:** Refresh and display the remote branches list correctly after a pull,
consistent with the repository's updated remote-tracking branches.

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

### Changes list: path tooltip only when the name is truncated

**Problem:** File rows in the changes table set `Label::truncate()` and
`show_tooltip_when_elided(false)`, but still attach `.help_text(...)` with the
full path (or rename `source → dest`) on every hover (`src/ui/changes/table.rs`).
The same pattern appears on submodule and index-only rows
(`src/ui/changes/submodule.rs`, `src/ui/changes/tracked.rs`). When the **File**
column is wide enough to show the whole label (ungrouped or grouped basename),
hover still opens a tooltip that covers neighbouring rows (screenshot 2026-12-20).

**Goal:** Show path/rename tooltips **only** when the painted label is elided
(truncated). Follow the filter-tab pattern in `src/ui/changes/header.rs`
(`galley.elided` before `help_text`). When text fits, no tooltip on hover; when
truncated, tooltip shows the full repository-relative path (and rename pair if
applicable). Cover main file rows, submodule file rows, and unchanged index rows;
optional shared helper to avoid duplicating layout measurement.

**Likely touch points:** `src/ui/changes/table.rs`, `src/ui/changes/submodule.rs`,
`src/ui/changes/tracked.rs`, `src/ui/changes/label.rs`; tests in
`src/ui/changes/tests/` (assert no tooltip / no `help_text` when label not elided
at a wide column width).

**Status:** Not started

### Changes context menu: Show Changes opens the comparison editor

**Problem:** In the **Changes** file list context menu (below **Open**, above **Index
Editor**; screenshot 2026-12-20), **Show Changes** only updates the row
selection: `FileAction::ShowChanges` calls `select_change` /
`select_submodule_file` (`src/ui/changes/menu.rs`,
`src/ui/changes/submodule.rs`). It does not mirror **Query → Show Changes**
(F4), which loads the diff and focuses the comparison UI via
`show_selected_changes` (`src/app/compare.rs`). If the file was already
selected, `select_change` leaves `active` unchanged, so no
`explicit_diff_pending` / reload runs and the diff panel may stay empty or on
another file. Submodule rows have the same gap when the file is already
selected (`explicit_read` is not set).

**Goal:** **Show Changes** from the Changes context menu (and submodule file
menu) should open the **change comparison editor** for that file—the in-app diff
view for working-tree/index changes (not **Index Editor**, not external diff).
Behavior should match **Query → Show Changes** / F4 for the targeted row:
ensure diff load/reload, show the Diff panel content for that path, and focus
or reveal the comparison area as the main-window layout already does for an
explicit diff request.

**Likely touch points:** `apply_file_action` / `apply_submodule_file_action`,
reuse or call `show_selected_changes` with the context-menu target index,
`reload_selected_diff`, submodule preview read path; tests in
`src/ui/changes/tests.rs`, `src/ui/toolbar/tests/menu_branch_query_tools.rs`
(context menu vs F4 parity).

**Status:** Not started

### Always show the full project name

**Problem:** Project names in the project list can be truncated, making it
difficult to distinguish projects.

**Goal:** Keep the full project name visible in the project list, including
when names are long.

**Status:** Not started

### Fix incorrect rendering in the Pull Requests dialog

**Problem:** Content in the Pull Requests dialog is displayed incorrectly.

**Goal:** Correct the dialog layout so pull request information is displayed
clearly and without clipping or overlap.

**Status:** Not started

### Dim a modal window's parent, not the main window

**Problem:** When a modal window is shown from a secondary window, the main
window is dimmed instead of the window that opened the modal.

**Goal:** Dim the modal window's direct parent so the visual focus and modality
are associated with the correct window, including dialogs opened from the Pull
Requests window.

**Status:** Not started

## Git

### Do not hide or redact Git error messages

**Problem:** Git command error formatting currently redacts and hides parts of
Git diagnostics (for example via `redact` / `redact_diagnostic`, non-UTF-8
placeholders, and output-hidden placeholders in `src/git/diagnostics.rs`),
preventing users from seeing the full Git error message.

**Goal:** Stop hiding or redacting content in Git error messages so the user
sees the actual Git error output without hidden/redacted fragments.

**Likely touch points:** `src/git/diagnostics.rs` and its tests.

**Status:** Not started