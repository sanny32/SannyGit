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

## AI

### Show AI provider error details to the user

**Problem:** Failed AI calls (commit message, conflict solver, model list, and
similar) often surface only an HTTP status plus static guidance. OpenAI-compatible
paths use `api_error`, which explicitly says provider error details are hidden;
Copilot replaces many failures with a generic connection/access message. Users
cannot see the provider’s own reason (quota, model name, auth, bad request, etc.).

**Goal:** Do not hide information from AI providers. Include the provider’s error
payload or message in the user-facing error dialog alongside the HTTP status.
Still redact secrets if a response echoes an API key or similar credential; do
not strip the rest of the provider message for that reason alone.

**Likely touch points:** `src/llm/client.rs` (`api_error`, HTTP error handling),
`src/llm/copilot.rs` (`copilot_api_error`), ChatGPT / conflict solver error
paths, `src/llm/tests.rs` (`provider_errors_show_only_status_and_static_guidance`),
`src/llm/conflict/tests.rs` (HTTP error assertions).

**Status:** Not started
