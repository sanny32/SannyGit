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

### Add SmartGit-style context menus to the Branches panel

**Problem:** The Branches panel is missing the context menus shown in SmartGit,
so branch actions are not directly available from the relevant branch or group.

**Goal:** Add context menus to the Branches panel, including **Add Branch...**
for local branches and applicable branch actions such as **Push To...**,
**Pull...**, **Fetch More...**, **Rename...**, **Delete...**, **Copy URL**,
**Set Depth...**, and **Properties...**. Enable or disable actions according to
the selected branch and repository state.

**Status:** Implemented. Local Branches and feature groups offer **Add Branch…**.
Remote branches stay flat (`origin/main`). The **Remote Branches** header offers
**Fetch**, **Fetch More…**, **Pull…**, **Push To…**, **Rename…**, **Delete…**,
**Copy URL**, **Set Depth…**, and **Properties…** for the only remote, or one
submenu per remote when there are several. The checked-out local branch also
offers **Pull…**. Actions follow the same enablement rules as the Branch and
Remote menus.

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

### Settings: expose all AI prompts for editing (global and per repository)

**Problem:** Only **commit message** system instructions are user-editable today
(`llm::Config::instructions` on **Settings → Commit messages** and the
repository **Prompt** tab via `repository_llm_instructions` /
`src/ui/settings/ai_forms.rs`). Other LLM flows keep prompts in code or bundled
assets:

- **Conflict solver** system text: `CONFLICT_SOLVER_INSTRUCTIONS` in
  `assets/prompts/conflict-solver/en.txt` (`src/llm/conflict.rs`).
- **Tag suggestion** system text: `TAG_SUGGESTION_INSTRUCTIONS` in
  `assets/prompts/tag-suggestion/en.txt`; the user message is assembled in code
  (`tag_suggestion_prompt` in `src/llm/tag_suggestion.rs`).
- **Commit message** user preamble (“Generate a commit message for these
  changes:”, branch line) is fixed in `generation_user_content`
  (`src/llm/prompt.rs`).

Teams cannot tune tone, output format, or locale-specific rules for conflict AI
or tagging without rebuilding the app, and repository overrides do not cover
those features.

**Goal:** Move **every** LLM system prompt (and, where it is product text rather
than dynamic data, the user-message template) into **Settings → AI** with the
same **per-repository override** story as commit instructions (repository AI
dialog / `repository_llm_configs` or dedicated prompt overrides). For each
feature: multiline editor, **Reset to default** from bundled `assets/prompts/*`,
persistence in preferences, and runtime reads through `effective_*_config` (or
equivalent) so conflict solver and tag suggestion honor repository settings.
Keep placeholders documented (e.g. patch body, conflict context, tag history
blocks) if templates stay parameterized. Consider grouping editors under a
**Prompts** subsection on the global AI page and matching tabs in **Repository
AI Settings** instead of splitting commit text only across **Commit messages**.

**Likely touch points:** `src/llm/config.rs` (new prompt fields or nested struct),
`src/llm/prompt.rs`, `src/llm/conflict.rs`, `src/llm/tag_suggestion.rs`,
`src/app/llm_actions.rs` (`effective_generation_config`), `src/app/state.rs`
(persist overrides), `src/ui/settings/pages.rs`, `src/ui/settings/ai_forms.rs`
(`instructions_form`, `repository_llm_prompt_tab`), repository settings window
(`src/app/settings_window.rs`, `src/ui/repository_dialogs/`), `locales/*.yml`,
`src/ui/settings/tests/repository_settings.rs`, `src/llm/tests.rs`.

**Status:** Not started
