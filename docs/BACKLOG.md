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

## UI — Submodules dialog

### Submodule list as table; operation buttons on one row

**Problem:** The **Submodules** dialog (`submodules_dialog` in
`src/ui/repository_dialogs/submodules.rs`) paints entries as plain
`selectable_label` rows in a short `ScrollArea`, not a structured list/table with
columns (path, status, commit, URL). Action buttons (**Open**, **Initialize…**,
**Synchronize…**, …) sit in `ui.horizontal_wrapped`, so at the default dialog
width they break into **two rows** (screenshot 2026-12-01). That looks uneven
next to SmartGit-style submodule management and other SannyGit tables (changes,
journal, shortcut settings).

**Goal:** Show submodules in a **TableView**-style control (`egui_extras::TableBuilder`
and shared `table_header_*` patterns from `src/ui/changes.rs` or
`src/ui/journal/commit_files.rs`): selectable row, columns for path, status,
describe/branch, short commit, and URL when present. Empty and loading states stay
inside the table body. Lay out operations in a **single** horizontal row (wider
dialog, smaller padding, overflow menu, or grouped primary/secondary actions) —
no wrapped second row at 580 px. Keep enablement via `menu_action_enabled` and
footer hint text; update layout tests in
`src/ui/repository_dialogs/tests.rs` (`submodules_dialog_fits_in_both_themes`).

**Likely touch points:** `src/ui/repository_dialogs/submodules.rs`,
`src/submodules.rs` (`Submodule` fields), `src/ui/controls/mod.rs` (table helpers),
`src/ui/repository_dialogs.rs` (dialog width), `src/app/repositories/submodule_workflow.rs`.

**Status:** Not started

## UI — Multi-window (Windows shell)

### Distinct window titles in Task Manager when several main windows are open

**Problem:** With two repository windows (e.g. **Open In New Window** via
`src/repository/desktop.rs`, `SANNYGIT_SECONDARY_WINDOW`), Windows Task Manager
lists both under the executable **FileDescription** (“SannyGit desktop Git client”
from `build.rs`) but only one child row shows the SmartGit-style caption
`{name} - [{path}] - SannyGit {version}`; the other stays the generic description
string (screenshot 2026-12-02). That makes it hard to tell which window is which
in Task Manager, Alt+Tab, and the taskbar when multiple instances run.

**Goal:** Every main viewport keeps a unique, repository-aware **Title** on the
native HWND from first paint through repo open/switch/close:

- Secondary processes get `main_window_title` / `sync_main_window_title` as soon
  as `SANNYGIT_OPEN_REPOSITORY` or the selected repo is known, not only after long
  idle frames.
- No window remains on the PE **FileDescription** as its visible caption.
- Titles stay in sync when switching repositories in that window; empty-state
  windows use a distinguishable title (e.g. `SannyGit {version}` plus window
  index or “no repository”) so two empty windows are not identical in the shell.
- Verify on Windows 10/11 Task Manager (expanded app group), taskbar hover, and
  Alt+Tab.

**Likely touch points:** `src/branding.rs` (`main_window_title`,
`sync_main_window_title`), `src/main.rs` (initial `with_title`,
`SANNYGIT_SECONDARY_WINDOW`), `src/app/frame.rs`, `src/repository/desktop.rs`
(`spawn_window`, `SANNYGIT_OPEN_REPOSITORY`), `src/native_window.rs` (Windows
`SetWindowText` / first presentation if egui title lags), `build.rs`
(`FileDescription` only affects fallback, not per-window identity).

**Status:** Not started

## Accessibility — keyboard navigation

### Tab order between controls (Shift+Tab reverse)

**Problem:** Desktop users expect **Tab** / **Shift+Tab** to move focus through
interactive controls (toolbar, file list, commit message, dialogs, settings forms).
SannyGit relies on egui defaults and ad-hoc focus (`request_focus`, list
`focus_id` in `src/ui/changes.rs` clears on Tab). Many panels use custom-painted
rows and non-focusable buttons; modal dialogs do not document a consistent tab ring.
`shortcut_from_input` intentionally ignores bare **Tab** (not a menu shortcut).
Release checklist still lists keyboard-only operation as unverified.

**Goal:** Define and implement a predictable tab order for the Working Tree and
shared dialogs:

- All primary inputs, buttons, checkboxes, and list regions participate in egui’s
  focus chain (or explicit `tab_index` / `push_id` ordering where needed).
- **Tab** forward and **Shift+Tab** backward; focus visible (theme focus stroke).
- Skip disabled controls; trap focus inside modal layers until dismissed.
- Do not steal **Tab** from multiline fields except when adding optional
  “focus next field” behavior where SmartGit does the same.
- Add focused UI tests or kittest coverage for at least Settings, Clone wizard,
  and commit panel; note gaps in `docs/ui-testing/`.

**Likely touch points:** `src/ui/mod.rs`, panel modules (`toolbar`, `changes`,
`commit_panel`, `settings.rs`), `src/ui/controls/dialog_style.rs` (modal focus),
`eframe`/`egui` `Style` focus visuals, `src/shortcuts.rs` (no conflict with Tab),
`.agents/docs/ui.md`, `docs/RELEASE_CHECKLIST.md` keyboard section.

**Status:** Not started
