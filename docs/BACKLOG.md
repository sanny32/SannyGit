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

### Background status refresh: one error dialog, pause polling, red repo icon

**Problem:** When automatic repository status refresh fails (working-tree poll
every ~2s in `check_working_tree`, related snapshot/index reads, or comparable
background updates), `working_tree_error` keeps setting `workspace.error` and
`collect_errors` can surface **Attention required** modals again when the message
changes slightly or sources flap (`src/app/working_tree.rs`, `src/app/errors.rs`).
The repository list still shows the normal provider/folder icon with no degraded
state (`src/ui/repositories.rs`), so users get repeated popups while the repo
looks healthy.

**Goal:** On the first failure of an **automatic** status refresh for a repository
path, show the error **once** (modal or single queued dialog), mark that repo as
**degraded**, and **stop** further automatic polls (working tree, tracking fast
path, and any tied ref/history triggers) until the user recovers:

- Mark the repository row with a **red** icon (or red-tinted provider icon) and
  tooltip with the last error summary.
- Do not re-open the modal for the same failure while degraded; keep the diagnostic
  on the repo and in status/tooltip.
- **Resume** automatic polling after an explicit user action succeeds: **Refresh**,
  reopen/switch repository, successful manual reload, or fixing Git path/settings
  (clear `working_tree.error` / tracking error and degraded flag together).

Explicit user-initiated refresh may still show errors immediately; automatic
background refresh must stay quiet after the first notice.

**Likely touch points:** `src/app/working_tree.rs` (`working_tree_error`,
`CHECK_INTERVAL`, `degraded` / pause flag on workspace or per-repo state),
`src/app/errors.rs` (`collect_errors`, dedupe by repo + source),
`src/app/tracking.rs` (`Monitor::update` — align with pause), `src/models.rs` or
`repository_list` metadata for `health`, `src/ui/repositories.rs`
(`repository_row_in_section` icon color `palette.removed_text`), `src/app/operation/result.rs`,
tests in `src/app/tests/session.rs` and `src/app/working_tree/tests.rs`.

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

### Honor WindowButtons in Wayland window decorations

**Problem:** About requests that Minimize and Maximize be disabled, but winit
ignores `WindowButtons` on Wayland. The Adwaita frame still shows both buttons
on Ubuntu GNOME Wayland.

**Goal:** About shows only Close in its title bar. The main window keeps its
usual controls. Verify both windows on Ubuntu GNOME Wayland.

**Options:** Patch the pinned winit to honor `WindowButtons` in its client-side
frame, or wait for upstream support in a version compatible with eframe.

### AI dialogs: provider icon and token counts in the status bar

**Problem:** Dialogs that offer AI actions (today **Conflict Solver** via **AI
Solver** in `src/ui/conflict/toolbar.rs`) paint a bottom status strip with text
only (`status_bar` in `src/ui/conflict.rs`: “Ready”, “Resolving…”, `ai_status`).
The main window status bar already shows the active AI provider icon on the right
(`connection_indicator` in `src/ui/status_bar.rs`). After AI generation, conflict
solve records `TokenUsage` via `record_llm_usage_totals` but does not surface
input/output counts in the dialog UI. The commit panel does show an optional
**↑input ↓output** badge (`draw_token_usage_badge` in `src/ui/commit_panel.rs`).

**Goal:** For every modal/child dialog that exposes AI features (Conflict Solver
now; future AI helpers use the same pattern), extend the **right side** of the
dialog status bar:

1. **Provider icon** — same mapping as the main status bar (OpenAI, GitHub Copilot,
   or API-key provider when configured); clickable opens repository/global **AI**
   settings. Hide or show disconnected state consistently with `effective_generation_config`.
2. **Token summary** — after a successful AI call in that dialog session, show
   compact **input / output** counts immediately **before** the provider icon
   (reuse `format_token_count` and commit-panel styling; respect
   `show_commit_token_usage` or a shared “show AI token counts” preference).
   Clear or update on the next AI run; optional tooltip with last-call and session
   totals.

Layout: left — status message (and line/column where applicable); right —
`[tokens] [provider icon]` right-to-left, without crowding cancel controls during
**ai_solving**.

**Likely touch points:** `src/ui/conflict.rs` (`status_bar`), shared helper
(e.g. `src/ui/ai_status.rs` or `controls/`), `src/ui/status_bar.rs`
(`connection_indicator` — extract provider icon resolution), `src/ui/commit_panel.rs`
(badge drawing), `src/app/conflict.rs` (`Dialog` — store `last_ai_tokens`),
`src/app/conflict/ai.rs` (`poll_conflict_ai`), `src/app/settings_window.rs`
(`applied_ai_connection`), `src/preferences.rs`, layout tests for conflict status
bar in both themes.

**Status:** Not started
