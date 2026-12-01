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

## UI — Modal dialogs (in-app header drag)

### Move cursor while dragging dialog by title header

**Problem:** In-app modal dialogs use a draggable title header
(`header_with_icon` + `header_drag` in `dialog_style.rs`). The drag affordance
uses `on_hover_and_drag_cursor(CursorIcon::Default)`, so the pointer stays the
normal arrow while pressing and moving the header — not the expected “move in all
directions” icon. This applies to shared `dialog_style` modals, not the OS title
bar.

**Goal:** When the user presses the left button on the dialog header drag region,
show a move cursor (egui `CursorIcon::Grab` while dragging, or `Move` if that
matches SmartGit). On hover without press, keep the default arrow (or a subtle
hint if desired). Restore the previous cursor on mouse release. Scope: top modal
layer header drag only; do not change native window chrome.

**Likely touch points:** `src/ui/controls/dialog_style.rs` (`header_with_icon`,
`Modal` drag offset logic), `src/ui/controls/dialog_style/tests.rs`
(`dragging_header_text_moves_the_modal` — extend with cursor checks if feasible).

**Status:** Not started

## UI — Clone wizard

### Prefill repository URL/path from clipboard on open

**Problem:** Opening **Clone** leaves the **Repository** step empty even when the
clipboard already holds a git remote URL, SCP-style address (`git@host:repo.git`),
or a local path the wizard accepts. Users must paste manually after opening the
dialog (SmartGit-style flows often seed the field from the clipboard).

**Goal:** When the clone wizard opens on step **Repository** (menu, welcome, or
manager entry), read the system clipboard once. If the trimmed text is a single
line that looks like a clone source the wizard can resolve (`clone_form.resolve`,
`Provider::from_remote_url`, existing URL/path rules in `clone_source`), insert it
into the active input and pick the matching **provider** when applicable. Do not
replace non-empty user input on later frames; skip multiline text, whitespace-only
content, and arbitrary prose. Clipboard read failures are silent (field stays
empty).

**Likely touch points:** `src/app/menu_actions.rs` (`MenuAction::Clone`),
`src/app/clone_wizard.rs` (`prepare_clone_wizard`), `src/ui/clone_dialog.rs`
(`source_page`, `show`), `src/clone_source.rs` (`Form`, `Provider::from_remote_url`,
`resolve`), shared clipboard helper using `eframe`/`egui` clipboard APIs;
`src/app/repositories.rs` (`clone_form`); tests in `src/ui/clone_dialog.rs` or
`src/clone_source.rs`.

**Status:** Not started

## UI — Menu bar

### Edit menu matches SmartGit (selection, copy, filter, toolbar)

**Problem:** The **Edit** menu is only standard text-editing commands (Undo, Redo,
Cut, Copy, Paste, Select All) via `EditAction` in `src/menu.rs`. SmartGit’s
**Edit** menu is repository-centric: filter and selection in the files list,
path copy actions, journal copy when relevant, clear output, and **Configure
Toolbar…**, with shortcuts such as **⌘F**, **⌥⌘A**, **⌃⌘C**, **⇧⌘C**, **⌘⌫**
(screenshot from 2026-12-01). The same commands already exist partly in the
changes list context menu (`src/ui/changes/menu.rs`) but are not in the menu bar,
and items like **Filter Files**, **Select Committable Files**, **Clear Output**,
and **Configure Toolbar** are missing.

**Goal:** Replace or extend the top-level **Edit** menu to mirror SmartGit’s
structure and grouping:

1. **Filter Files** — focus/filter the working-tree file list (shortcut **⌘F**).
2. **Select Committable Files**, **Select Directory**, **Select Repository Root**
   — same behavior as the changes context menu; disable when nothing applies.
3. **Copy Name**, **Copy Path**, **Copy Relative Path** — selection-based copy;
   **Copy Message**, **Copy ID** when history/journal selection is active.
4. **Clear Output** — clear the relevant output/console pane when present.
5. **Configure Toolbar…** — open toolbar customization (or stub with “not yet” only
   if the feature is separately backloged).

Wire shortcuts through `src/shortcuts/catalog.rs`, enable/disable via
`menu_action_enabled` (and native `update_enabled` on macOS). Keep standard
**Undo/Cut/Copy/Paste** available where platform conventions require (e.g. macOS
text fields / Services), without duplicating SmartGit’s Edit layout.

**Likely touch points:** `src/menu.rs` (`menu_title.edit`, new `MenuAction`
variants), `src/app/menu_actions.rs`, `src/ui/changes/menu.rs` (reuse
`FileAction` / selection helpers), `src/ui/changes/header.rs` (filter focus),
`src/native_menu.rs`, `src/ui/toolbar.rs` (`menu_items` on non-macOS),
`src/shortcuts/catalog.rs`, `locales/*.yml`; menu parity tests like
`src/ui/changes/tests.rs`.

**Status:** Not started

### View menu matches SmartGit (navigation, toolbar, file visibility)

**Problem:** The **View** menu has only **Refresh** (`MenuAction::Refresh`; **F5**
is already in `shortcuts/catalog.rs`). SmartGit’s **View** menu groups file
navigation, layout toggles, and many checkable **status** visibility options with
shortcuts (screenshot from 2026-12-01), for example:

- **Previous Change** / **Next Change** (**⇧F6** / **F6**)
- **Refresh**, **Show Toolbar** (checked)
- **Separate Working Tree and Index**, **Files from Subdirectories** (**⌘0**)
- **Show Unchanged Files** (**⌘1**) through **Show Files From Submodules** (**⌘7**),
  several checked by default (e.g. unversioned, submodule files)
- **Enter Full Screen** (**⌃⌘F**)

Some overlap exists elsewhere: **Refresh** and **Full Screen** live under
**Window** / shortcuts; **Show Ignored Files** and scope toggles appear in the
changes **View** popup (`src/ui/changes/header.rs`), not in the menu bar. Most
SmartGit visibility flags and **Show Toolbar** are not implemented.

**Goal:** Expand `menu_title.view` to SmartGit’s structure and separators;
reflect checked state on toggles; wire the **⌘1**–**⌘7** (and related) shortcuts.
Reuse or extend `preferences` / status loading (`show_ignored_files`,
`changes_scope`, `changes_group_directories`, git status flags) where they exist;
add missing flags (unchanged, unversioned, assume-unchanged, skipped, rename
source, submodule files, separate WT/index, subdirectories, toolbar visibility).
**Previous/Next Change** should move selection in the working-tree/diff view.
Move or duplicate **Enter Full Screen** under **View** with SmartGit’s shortcut
if **Window** keeps a copy for parity. Menu items disable when no repository or
while busy, matching SmartGit.

**Likely touch points:** `src/menu.rs` (`menu_title.view`, new `MenuAction`s),
`src/app/menu_actions.rs`, `src/ui/changes/header.rs` (`view_menu` — share logic
with menu bar), `src/app/working_tree.rs` / `git` status loading,
`src/preferences.rs`, `src/shortcuts/catalog.rs`, `src/ui/toolbar.rs` (toolbar
show/hide), `src/native_menu.rs` (checked items if supported), navigation in
`src/ui/changes/*` or diff panel; `locales/*.yml`.

**Status:** Not started

### Remote menu matches SmartGit (fetch/pull/sync/push and remote CRUD)

**Problem:** The **Remote** menu lists **Fetch**, **Pull**, **Push**, **Push Tag**,
then **Manage Remotes** and a **Submodule** submenu (`src/menu.rs`). SmartGit’s
**Remote** menu uses a different order, labels with ellipses on dialogs, extra
commands, and shortcuts (screenshot from 2026-12-01):

1. **Pull…** (**⌘↓**), **Fetch** (**⇧⌘↓**), **Fetch All**, **Fetch More…**
2. **Synchronize…** (**⌘Y**)
3. **Push** (**⌘↑**), **Push To…** (**⇧⌘↑**), **Push Up To…** (disabled when N/A)
4. **Add…**, **Rename…** (**F2**), **Delete…**
5. **Submodule** and **Subtree** submenus
6. **Set Depth…**, **Properties…**

Several pieces exist outside the menu bar (toolbar **Sync**, branch **Push To…**,
`push_up_to` dialog, remote manager, submodule actions) but are not grouped like
SmartGit. **Fetch All**, **Fetch More**, **Subtree**, **Set Depth**, and
per-remote **Add/Rename/Delete** are missing or only partially covered.
**Push Tag** is not in SmartGit’s Remote menu (may belong under **Branch** or
elsewhere).

**Goal:** Restructure `menu_title.remote` to SmartGit’s sections and separators;
hook actions to existing flows (`open_remote`, `remotes::Operation`,
`remote_dialog`, `push_up_to`, submodule `MenuAction`s, manage remotes). Add
missing commands or gate as **Not implemented** only where ROADMAP defers them.
Align shortcuts with SmartGit (**⌘↓** / **⇧⌘↓** / **⌘Y** / **⌘↑** / **⇧⌘↑**,
**F2**) via `src/shortcuts/catalog.rs`; resolve overlap with current Page Up/Down
bindings if needed. Enable/disable per repository, busy state, and selection like
other menus.

**Likely touch points:** `src/menu.rs`, `src/app/menu_actions.rs`,
`src/app/remotes.rs`, `src/ui/remote_dialog.rs`, `src/ui/push_up_to.rs`,
`src/remotes.rs`, `src/ui/repositories/menus.rs` (reference patterns),
`src/native_menu.rs`, `src/shortcuts/catalog.rs`, `locales/*.yml`.

**Status:** Not started

### Local menu matches SmartGit (working tree, index, stash, maintenance)

**Problem:** The **Local** menu has **Stage**, **Unstage**, **Commit**, an **LFS**
submenu, **Discard**, and **Stashes** (`src/menu.rs`). SmartGit’s **Local** menu
is much larger, grouped by separators, with context-sensitive enablement and
shortcuts (screenshot from 2026-12-01), including:

1. **Fix Line-Endings…**, **Stage** (**⌘T**), **Unstage** (**⇧⌘T**), **Index Editor**
   (**⌥⌘T**)
2. **Ignore…** (**⌘I**), **Edit Ignore File…**, **Move or Rename…** (**F2**),
   **Resolve** (submenu)
3. **Toggle ‘Assume Unchanged’**, **Toggle ‘Skip Worktree’**, **Fix Case-Change…**
4. **Commit…** (**⌘K**)
5. **Reset…** (**⌘R**), **Reset Advanced…** (**⇧⌘R**), **Undo Last Commit…**
   (**⌥⌘R**)
6. **LFS** (submenu)
7. **Discard…** (**⌘Z**), **Remove…** (**⌘-**), **Delete…** (**⌘⌫**),
   **Clean Working Tree…**
8. **Stash All…** (**⌘S**), **Stash Selection…**, **Apply Stash…** (**⇧⌘S**),
   **Rename Stash…** (**F2**), **Drop Stash…**
9. **Run Garbage Collector…**

Many commands exist in the changes context menu, journal/branch menus, stash UI, or
are listed in `docs/ROADMAP.md` as partial/absent (index editor depth, assume
unchanged, skip worktree, clean working tree, undo last commit, stash rename, gc).
They are not exposed in the menu bar with SmartGit’s layout.

**Goal:** Restructure `menu_title.local` to SmartGit’s sections and labels
(ellipsis on dialogs). Wire each item to existing handlers where possible
(`open_discard`, ignore/rename/resolve from `changes/menu.rs`, reset from journal
or branches, LFS `MenuAction`s, stash flows). Add missing features per ROADMAP
phases or disable with accurate help text until implemented. Align shortcuts
(**⌘T**, **⇧⌘T**, **⌥⌘T**, **⌘I**, **⌘R**, **⇧⌘R**, **⌥⌘R**, **⌘Z**, **⌘S**,
**⇧⌘S**, etc.) in `shortcuts/catalog.rs`; note macOS **⌘Z** vs Undo conflict.
Enable/disable from selection, file kind, stash state, and busy flags like
SmartGit.

**Likely touch points:** `src/menu.rs`, `src/app/menu_actions.rs`,
`src/ui/changes/menu.rs`, `src/ui/stash.rs`, `src/app/stash.rs`,
`src/ui/ref_management/*`, `src/ui/ignore.rs`, `src/ui/lfs_dialogs.rs`,
`docs/ROADMAP.md` (parity table), `src/native_menu.rs`, `src/shortcuts/catalog.rs`,
`locales/*.yml`.

**Status:** Not started

### Branch menu matches SmartGit (checkout, history ops, refs, tracking)

**Problem:** The **Branch** menu leads with a flat **Git-Flow** submenu, then
**Create**, **Switch**, **Rename**, **Delete**, **Merge**, **Rebase**
(`src/menu.rs`). SmartGit’s **Branch** menu uses a different order and more
commands, with context-sensitive graying and shortcuts (screenshot from
2026-12-01):

1. **Git-Flow** (submenu), **Check Out…** (**⌘G**)
2. **Merge…**, **Cherry-Pick…**, **Revert…**, **Rebase** (submenu), **Bisect**
   (submenu), **Fast-Forward Merge**, **Continue**, **Abort** (during sequences)
3. **Add Branch…** (**F7**), **Add Tag…** (**⇧F7**), **Rename…** (**F2**),
   **Delete…**
4. **Modify…**, **Split…**, **Squash…** (**⌘J**), **Edit Message…** (**F2**),
   **Edit Author…**, **Rebase Interactive From…** (commit-modify group; often
   disabled without history selection)
5. **Set Tracked Branch…**, **Stop Tracking…**

Cherry-pick, revert, fast-forward, continue/abort, and tracking live in journal or
branches context menus (`src/ui/journal/menu.rs`, `src/ui/branches/menus.rs`) but
not in the menu bar. **Add Tag**, **Bisect**, interactive rebase submenu, and
history rewrite items are missing or only partially in ROADMAP. **Create branch**
uses **F7** in shortcuts; SmartGit uses **F7** for **Add Branch** and **⇧F7** for
**Add Tag**.

**Goal:** Restructure `menu_title.branch` to SmartGit’s sections and ellipsized
dialog labels. Route actions to existing flows (checkout, merge/rebase dialogs,
`CommitAction`, branch ref menus, git-flow `MenuAction`s, merge continue/abort in
`changes/header.rs`). Add or stub missing features per `docs/ROADMAP.md`. Wire
**⌘G**, **F7**, **⇧F7**, **F2**, **⌘J** (and Rebase submenu entries) in
`shortcuts/catalog.rs`. Enable/disable from ref selection, merge/rebase/cherry-pick
state, and busy flags.

**Likely touch points:** `src/menu.rs`, `src/app/menu_actions.rs`,
`src/ui/branches/menus.rs`, `src/ui/journal/menu.rs`, `src/ui/merge.rs`,
`src/ui/ref_management/branch_action.rs`, `src/app/merge.rs`, `src/gitflow.rs`,
`src/native_menu.rs`, `src/shortcuts/catalog.rs`, `locales/*.yml`.

**Status:** Not started

### Query menu matches SmartGit (open, diff, log, blame, investigate)

**Problem:** The **Query** menu has **Reload History** and a placeholder **Blame**
(`pending` in `src/menu.rs`). SmartGit’s **Query** menu targets inspection of the
current selection (file, commit, or conflict) with shortcuts (screenshot from
2026-12-01):

- **Open** (active when a file can be opened)
- **Show Changes** (**F4**)
- **Conflict Solver**
- **Log** (**⌘L**)
- **Blame** (**⌥⌘L**)
- **Investigate** (**⌥⇧⌘L**)

Similar commands exist outside the menu bar: **Show Changes** and file **Log** in
`src/ui/changes/menu.rs`, **Conflict Solver** from the changes list, history/journal
from toolbar and branch menus. **Reload History** is not the same label or shortcut
as SmartGit **Log** (**⌘L**). **Blame** and **Investigate** are not implemented.
**F4** is bound to **Close** repository in `shortcuts/catalog.rs`, not **Show
Changes**.

**Goal:** Restructure `menu_title.query` to SmartGit’s items and separator; map
**Open** / **Show Changes** / **Conflict Solver** / **Log** to existing flows
(`open_file`, `select_change`, `open_conflict`, journal/history focus,
`open_file_log`, current-branch log). Add **Blame** and **Investigate** per ROADMAP
or keep disabled with accurate labels until implemented. Assign SmartGit shortcuts
(**F4**, **⌘L**, **⌥⌘L**, **⌥⇧⌘L**) via `shortcuts/catalog.rs`, resolving conflicts
with current bindings (e.g. **F4**). Enable/disable from selection, conflict state,
and `blocks_reads()` / busy flags.

**Likely touch points:** `src/menu.rs`, `src/app/menu_actions.rs`,
`src/ui/changes/menu.rs`, `src/app/conflict.rs`, `src/app/compare.rs`
(`open_file_log`), `src/ui/journal.rs`, `src/ui/conflict.rs`, new `MenuAction`
variants, `src/native_menu.rs`, `src/shortcuts/catalog.rs`, `docs/ROADMAP.md`,
`locales/*.yml`.

**Status:** Not started

### Tools menu matches SmartGit (open, reveal, terminal, external edit)

**Problem:** The **Tools** menu only has **Preferences…**, **Light Theme**, and
**Dark Theme** (`src/menu.rs`). SmartGit’s **Tools** menu exposes external
navigation and editing for the current file or repository path (screenshot from
2026-12-01):

- **Open File** (disabled without a suitable file selection)
- **Reveal in Finder** (platform-specific “show in folder” label)
- **Open in Terminal** (repository or selection context)
- **Edit** (external editor / working-tree edit; disabled when not applicable)

The same capabilities exist in the changes file context menu (`Open File`,
**Reveal in Finder** / Explorer, etc.) and repository **Open** submenu
(`OpenInTerminal` in `src/ui/repositories/menus.rs`), but not in the menu bar.
Theme toggles and **Preferences** may need to move elsewhere to match SmartGit’s
overall menu map (e.g. application menu or **Window**) when **Tools** is
repurposed.

**Goal:** Replace or extend `menu_title.tools` with SmartGit’s four commands;
reuse `FileAction::Open` / `Reveal`, `RepositoryJob::OpenInTerminal`, and external
edit entry points. Use platform-aware reveal labels. Enable/disable from selected
file, repository root, `blocks_reads()`, and busy state. Relocate **Preferences**
and theme actions only if required for parity without losing discoverability.

**Likely touch points:** `src/menu.rs`, `src/app/menu_actions.rs`,
`src/ui/changes/menu.rs`, `src/ui/repositories/menus.rs`,
`src/repository/desktop.rs` (terminal commands), external tool prefs in
`src/preferences.rs`, `src/native_menu.rs`, `locales/*.yml`.

**Status:** Not started

### Review menu matches SmartGit (pull request, sync, configure)

**Problem:** The **Review** menu has a single disabled placeholder **Review…**
(`pending("menu.review")` in `src/menu.rs`). SmartGit’s **Review** menu targets
hosting-based code review (screenshot from 2026-12-01):

- **Create Pull Request…** (**⌃⌥U**; disabled when no applicable remote/branch)
- **Sync** (**⇧F5**; refresh review/CI state)
- **Configure…** (review integration settings)

`docs/ROADMAP.md` notes there is no hosting API integration yet; the Review menu
is intentionally absent beyond a stub. **F5** is **Refresh** in **View**; **⇧F5**
is unused in `shortcuts/catalog.rs` and could serve **Review → Sync**.

**Goal:** Replace the placeholder with SmartGit’s three items and separators.
Implement in slices per ROADMAP: at minimum **Configure…** (URLs, tokens, provider
detection from `clone_source::Provider` / remote URL), then **Sync** and **Create
Pull Request…** when API or browser-deep-link flows exist. Wire **⌃⌥U** and **⇧F5**
in `shortcuts/catalog.rs`. Enable/disable from repository, remote, and auth state;
show accurate help when hosting is unsupported.

**Likely touch points:** `src/menu.rs`, `MenuAction` / `pending` removal,
`src/app/menu_actions.rs`, future `review` or hosting module,
`src/repository/discovery.rs` (`hosting_provider`), `src/shortcuts/catalog.rs`,
`docs/ROADMAP.md` (Review phase), `src/native_menu.rs`, `locales/*.yml`.

**Status:** Not started
