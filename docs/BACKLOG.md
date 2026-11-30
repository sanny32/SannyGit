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

## UI — Repositories panel

### Preference to show repository path under the name (both themes)

**Problem:** The local path appears under the display name only in **Modern**
interface style (`repository_row` when `palette.panel_radius > 0`). **Classic**
rows are single-line (name + optional branch suffix only). There is no user
setting to show or hide the path; layout is tied to interface style, not
preference.

**Goal:** Add a persisted preference (e.g. under **Settings → User Interface**)
such as “Show repository path” that, when enabled, paints the repository
directory under the name in **both** light and dark themes and in **Classic** and
**Modern**, with truncation and tooltip on elision. When disabled, keep today’s
compact single-line row in Classic and decide whether Modern still shows path by
default or follows the toggle. Row height, separators, and drag preview must
stay stable.

**Likely touch points:** `src/preferences.rs` (new field + serde default),
`src/ui/settings.rs` (Appearance or General page), `src/ui/repositories.rs`
(`repository_row`, `repository_row_height`, `paint_repository_drag_image`), layout
tests in `src/ui/repositories.rs`.

**Status:** Not started

## Observability — logging

### Refactor logging for humans, agents, and scenario replay

**Problem:** Application logging (`src/logging.rs`, `sannygit.log`, level in
**Settings → Logging**) is mostly ad-hoc `logging::record` strings. Git
diagnostics live separately (`git::diagnostics`, command errors in modals). A
support bundle or log tail is hard to tie to a user action sequence, repository
context, or UI state, which slows debugging for people and makes it difficult for
an AI agent to reconstruct “what happened before the error”.

**Goal:** Refactor logging into a coherent model:

- Stable **event names** and categories (UI action, background job, Git command,
  persistence, LLM) with consistent fields: timestamp, level, repository path,
  branch, operation id, duration, outcome.
- **Correlation**: one id per user-initiated operation spanning worker threads
  (open repo, commit, push, settings save).
- **Git**: structured command metadata (argv summary, exit code, sanitized stderr
  pointer) without secrets or full credential output.
- **Replay narrative**: ordered, grep-friendly lines so a log excerpt plus
  preferences version is enough to approximate the reproduction steps; optional
  “copy support info” that references the log path and redacts secrets.
- Keep the user-facing log level control; document what each level includes.
  Do not log passwords, tokens, or API keys.

**Likely touch points:** `src/logging.rs`, `src/git/process.rs` and
`src/git/diagnostics.rs`, `src/app.rs` worker results, `src/preferences.rs`
(`log_level`), `src/ui/settings.rs` (Logging page), `AGENTS.md` / `.agents/docs`
if agents should read logs.

**Status:** Not started

## Copy and branding

### Tagline: “A smart Git client”

**Problem:** The product subtitle still reads **A simple Git client** in the
About dialog and toolbar welcome/title strip.

**Goal:** Replace with **A smart Git client** everywhere that subtitle is shown,
in both themes. Update any UI tests that assert the old string.

**Likely touch points:** `src/ui/about.rs`, `src/ui/toolbar.rs`.

**Status:** Not started

## Git — Submodules (SmartGit parity)

### Submodule workflows and dialogs aligned with SmartGit

**Problem:** Submodule support is partial compared to SmartGit (`docs/ROADMAP.md`):
clone can recurse, status lists gitlinks, and **Repository → Submodules…** covers
add, init, update (incl. `--recursive`), reset gitlink to HEAD, and open in file
manager — but **deinit**, **sync**, and **unregister** are missing. The
`submodules_dialog` layout, copy, and action flow may not match SmartGit’s
**Submodules** window (list + detail, confirmations, error modals, progress in the
status bar). Discard and other operations still refuse submodule paths explicitly.

**Goal:** Audit SmartGit’s submodule commands and UI (same menu names as in
`docs/ROADMAP.md`). Bring SannyGit submodule **work** and **dialogs** to the same
coverage and UX:

- Implement missing Git operations with reviewed confirmations and background jobs.
- Unify the Submodules dialog with shared `dialog_style`, stable sizing, and the
  same operation→status-bar pattern as other repository dialogs.
- Clear states for uninitialized / dirty / detached submodule; safe handling in
  changes, fetch, and pull (`submodule.recurse` policy documented in UI).
- English strings and tooltips consistent with the rest of the app.

**Likely touch points:** `src/submodules.rs`, `src/ui/repository_dialogs.rs`
(`submodules_dialog`), `src/app/repositories.rs` (`Submodule`, jobs),
`src/repository/discovery.rs` (clone options), `src/discard.rs`, `src/menu.rs`,
`docs/ROADMAP.md` (update parity table when done).

**Status:** Not started

## UI — Settings (AI)

### Token usage statistics in Settings

**Problem:** AI commit-message generation records `TokenUsage` per request and
keeps a running **session** total on `CommitState` (`session_generation_tokens`,
`last_generation_tokens`). **Settings → AI** only offers a checkbox **Show token
counts after generation** (badge on the commit field). There is no place in
Settings to see how many tokens were used overall: no persisted totals, no split
by input/output, no per-provider or per-repository breakdown.

**Goal:** In Settings (application **AI** page and/or repository AI overrides),
show readable **token usage statistics**, for example:

- Last generation and current session (input / output / total), using
  `format_token_count`.
- Optional persisted counters (this app run vs stored lifetime — define scope in
  implementation).
- Reset or “clear statistics” without touching API keys.

Keep the existing commit-panel badge preference; statistics in Settings are
complementary, not a replacement.

**Likely touch points:** `src/llm.rs` (`TokenUsage`, generation result handling in
`src/app.rs`), `src/app/commit.rs`, `src/ui/settings.rs` (LLM / Commit messages
pages), `src/preferences.rs` or separate persistence if totals survive restarts,
`src/ui/commit_panel.rs` (single source of truth for incrementing totals).

**Status:** Not started

## UI — Git Flow

### Remove “(None)” from the Remote combo in configuration

**Problem:** In the Git Flow configuration dialog, the **Remote:** `ComboBox`
offers **(None)** as the first entry (`remote_combo` in `gitflow_dialog.rs`).
The screenshot (2026-11-30) shows **(None)** and **origin**; choosing “no remote”
is confusing when Git Flow expects pushes to a configured remote.

**Goal:** Drop the **(None)** selectable row. Default to the first configured
remote (or the saved draft remote); if the repository has no remotes, disable the
control and explain that remotes must be added under **Remote → Manage Remotes**.
Do not leave an empty-string remote pretending to be a valid choice.

**Likely touch points:** `src/ui/gitflow_dialog.rs` (`remote_combo`, Light/Full
mode rows), Git Flow config persistence in `src/app/repositories.rs` or
`src/gitflow.rs`, layout tests that mention **Remote:** in `gitflow_dialog.rs`.

**Status:** Not started

## UI — Conflict Solver

### “AI Solver” button for LLM-assisted conflict resolution

**Problem:** The text **Conflict Solver** window (`src/ui/conflict.rs`) offers
manual editing and block actions (Ours / Theirs / combined layouts) only. There
is no way to propose a merged result using the configured AI service, unlike
commit-message generation (`src/llm.rs`). `docs/ROADMAP.md` lists other AI helpers
(explain diff, reword) as absent; conflict resolution with AI is not implemented.

**Goal:** Add an **AI Solver** control on the conflict solver toolbar (next to
existing layout and block actions). On use:

- Send a bounded context for the current file (ours / base / theirs hunks, or the
  selected conflict block) to the same OpenAI-compatible / subscription stack as
  commit messages, respecting repository and global AI settings.
- Apply the model output as a **draft** in the working-tree pane; user must still
  review, edit, and save — no silent auto-stage.
- Show progress in the status bar; errors in modals; disable while busy or when
  AI is not configured.
- Respect token limits and redact secrets from logs.

**Likely touch points:** `src/ui/conflict.rs` (`toolbar`, `workspace`),
`src/app/conflict.rs` (`Dialog`, save/dirty), `src/conflict/*`, `src/llm.rs` and
`src/app.rs` (generation worker pattern from commit messages), optional new prompt
in `src/llm` or repository instructions, `src/ui/settings.rs` (AI pages).

**Status:** Not started

## UI — Native child windows (OS modals)

### No black flash when closing Settings / About / Conflict Solver

**Problem:** Native OS child windows (Preferences, About, text Conflict Solver)
are shown with `show_viewport_immediate`, `begin_modal` / `end_modal`, and
`paint_native_background`. When the user closes the window (X or OK), the client
area can flash **solid black** for a frame or longer before the viewport
disappears, especially on Windows with mixed-DPI and deferred
`prepare_child_presentation` / `finish_first_presentation`.

**Goal:** Closing any modal child viewport must not show a black fill: match
`palette.background` (light/dark) through teardown, or hide/destroy the surface
before the last paint. Verify on Windows, Linux, and macOS for Settings, About,
and Conflict Solver close paths (`Cancel`, **OK**, unsaved close confirm).

**Likely touch points:** `src/theme.rs` (`paint_native_background`, `native_viewport`
`with_visible(false)`), `src/native_window.rs` and platform `begin_modal` /
`end_modal`, `src/ui/settings.rs`, `src/ui/about.rs`, `src/ui/conflict.rs`
(close / `ViewportCommand::Close`), `src/app.rs`
(`finish_first_presentation` hook).

**Status:** Not started
