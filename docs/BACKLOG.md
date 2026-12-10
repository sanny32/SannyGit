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

### Directory group label for repository root: show "/" instead of "Repository root"

**Problem:** When **group by directory** is on, files at the repository root
(`directory_key` empty in `src/ui/changes/rows.rs`) get a folder header labeled
**Repository root** (`tr_msg("Repository root")` / `locales/*.yml`). SmartGit uses
the path separator **`/`** for the top-level group (screenshot 2026-12-09), which
is shorter and matches “paths from root” mentally.

**Goal:** Paint **`/`** as the directory header text for the empty-directory
group (both staged and unstaged sections when split). Keep full-path tooltips and
selection behavior (`Select Directory`, collapse key) unchanged. Remove or stop
using the **Repository root** string in this UI (menu **Select Repository Root**
stays as-is). Update `src/ui/changes/tests.rs` if assertions reference the old
label.

**Likely touch points:** `src/ui/changes/rows.rs` (label when `directory.is_empty()`),
`src/ui/changes/table.rs` / `paint_directory_header`, `locales/en.yml` and
`locales/ru.yml` (only if the key becomes unused elsewhere).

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

### Status bar: vertical alignment of repository path and folder icon

**Problem:** The selected-repository chip on the right of the bottom status bar
shows a folder icon and the full path (e.g. `D:/Work/NaftaSimulator`) on one line
(screenshot 2026-12-09). The icon and label are not vertically centered in the
26 px bar: the glyph block sits high, with more space below than above, and the
folder outline does not line up optically with the path text (`src/ui/status_bar.rs`,
RTL block: path `Label` in a `ui.scope` then `icons::paint` for `Icon::Folder`).

**Goal:** Center the folder icon and truncated path vertically within the status
bar (match branch name + `Icon::Branch` on the left). Use a single
`Align::Center` row (shared icon gutter height or `Layout::left_to_right`) instead
of misaligned siblings; keep 14 px icon size and path truncation at 45% width.

**Likely touch points:** `src/ui/status_bar.rs` (`Panel::bottom` inner layout,
repository path block ~lines 71–80), `src/ui/controls/icons.rs` (`paint` allocation);
optional kittest in `src/ui/status_bar/tests.rs` for vertical metrics.

**Status:** Not started

## AI

### Settings: configurable AI server response timeout

**Problem:** HTTP waits for LLM chat completion and related API calls use fixed
durations in code, not user preferences. OpenAI-compatible requests use
`api_client(config, …)` with **60** s (cloud) or **300** s (localhost/loopback)
for completions and **20** s for model listing (`src/llm/client.rs`).
Subscription paths hard-code **60** s on their clients (`src/llm/chatgpt.rs`,
`src/llm/copilot.rs`). Slow networks, large patches, or local models can hit
these limits with opaque `LLM request failed: …` errors; power users cannot
extend the wait without changing code.

**Goal:** Add a **response timeout** (seconds) on **Settings → AI** (global
`llm::Config`), persisted in app preferences and honored for per-repository
overrides where AI config is already customized. Apply to chat completion flows
(commit message, conflict AI, dialogs) for API-key and subscription providers
where the timeout is a single end-to-end HTTP limit (keep OAuth/login deadlines
separate). Sensible default matching today’s cloud **60** s; document that local
endpoints may need higher values; clamp to a safe min/max. Optional: keep a
shorter fixed cap only for **Fetch models** if listing should stay snappy.

**Likely touch points:** `src/llm/config.rs` (`Config`, default, serde),
`src/llm/client.rs` (`api_client`, `complete_chat_response`, `list_models`),
`src/llm/chatgpt.rs`, `src/llm/copilot.rs`, conflict generation in
`src/llm/conflict.rs`, `src/ui/settings/pages.rs` / LLM settings form,
`locales/en.yml` and `locales/ru.yml`, preference load/save in
`src/app/settings.rs`; tests in `src/llm/tests.rs` and
`src/ui/settings/tests/ai_usage.rs`.

**Status:** Not started
