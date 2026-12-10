# SannyGit roadmap compared with SmartGit

Compared on 2026-11-22. Parity audit for implemented phases: 2026-11-23.
**Working Tree menu implementation audited against source on 2026-12-07.**

The reference is the installed application `/Applications/SmartGit.app`,
build 261056, dated 2026-09-29. Command names come from the English catalog
`i18n/messages.pot` inside `Contents/Resources/Java/smartgit.jar`. SannyGit
status comes from the current source, chiefly `src/menu.rs`, `src/menu/items.rs`,
`src/shortcuts/catalog.rs`, and the panels under `src/ui/`.

SannyGit follows SmartGit's Working Tree window: menu bar, toolbar,
repositories, branches (including stashes), changes, diff, commit, journal,
status bar. The Log window in SmartGit is a separate history window. SannyGit
has a Journal plus a history window opened from a branch, tag, commit, or file.
SmartGit's Standard window, DeepGit, full hosting-provider review, and license
tooling are recorded here and are not the next Working Tree work.

This file is a comparison and a proposed order of work. It is not an
instruction to implement every phase.

## Progress summary

Rough completion of the **proposed phases** below (not full SmartGit menu
parity). Phase 7 continues only as an explicit project decision.

| Phase | Focus | Status | ~done |
| --- | --- | --- | ---: |
| 1 | Wire Log toolbar, tag merge helpers | **Complete** | 100% |
| 2 | Diff index editor, changes view, file actions | **Complete** | 100% |
| 3 | Commit/journal operations, sequence UI | **Complete** for phase scope | 100% |
| 4 | Pull, push safety, tracking, worktrees, remotes | **Complete** (including Fetch All, Push To, table-view Manage Remotes) | 100% |
| 5 | Repository list tools, external tools, SmartGit menus & shortcuts | **Complete** | 100% |
| 6 | Submodule, LFS, notes, bisect, interactive rebase, clean | **In progress** (LFS, Git-Flow, and full Submodule commands + table dialog ship) | 50% |
| 7 | Hosting Review, Standard window | **Started** (GitHub.com Review menu: Create PR, Sync, Configure) | ~15% |
| 8 | In-app application updates | **Not started** | 0% |

**Phases 1–6 combined (~equal weight): ~92%.** Including phases 7–8 in the
denominator: **~71%.**

See [Gap by SmartGit menu](#gap-by-smartgit-menu) for the comparison with
SmartGit and [Not a SannyGit goal](#not-a-sannygit-goal) for exclusions.
`docs/BACKLOG.md` tracks polish outside the proposed phases.

## Working Tree menu implementation

The shared menu catalog has **142 entries with handlers out of 164 (87%)**.
The count covers command rows at every submenu depth and excludes separators
and submenu headings. The 142 rows map to 139 distinct actions. New Window,
Full Screen, and Fast-Forward Merge each appear twice. These are counts of
SannyGit menu entries. The feature comparison below covers a wider scope,
including context menus and operations available from other controls.

**Implementation against the proposed menu scope: 142 of 156 entries (91%).**
The proposed scope excludes the 8 placeholders marked **Hide** below.
It includes 14 remaining commands across P1–P3. The current build still shows
all 164 entries, including the 22 disabled placeholders.

| Menu | With handlers | Disabled placeholders | Pending commands |
| --- | ---: | ---: | --- |
| Repository | 14 | 0 | — |
| Edit | 10 | 0 | — |
| View | 15 | 0 | — |
| Remote | 18 | 8 | Fetch More, Rename Remote, Set Depth, Subtree Add/Merge/Push/Reset/Split |
| Local | 34 | 1 | Undo Last Commit |
| Branch | 24 | 11 | Rebase To HEAD, Bisect Start/Good/Bad/Reset, Modify Commit, Split Commit, Squash, Edit Commit Message, Edit Commit Author, Rebase Interactive From |
| Query | 4 | 2 | Blame, Investigate |
| Tools | 15 | 0 | — |
| Review | 3 | 0 | — |
| Window | 4 | 0 | — |
| Help | 1 | 0 | — |
| **Total** | **142** | **22** | |

The native macOS menu and the in-window menu on Windows and Linux share the
catalog and dispatch rules. Commands with handlers can be disabled according
to selection and repository state. Review Create Pull Request and Sync require
a GitHub.com remote and a checked-out branch with a commit. Configure is
available for the selected repository. Git LFS availability and
operation-specific conditions gate LFS commands. Submodule Reset, Deactivate,
Deinit, and Unregister require a submodule target. The counts come from static
inspection of the catalog, dispatch, and availability rules.

### Priorities for the 22 disabled commands

This is the proposed order for menu work. It leaves the phase completion
figures above unchanged. Within each priority, the rows are listed in
implementation order. Commands marked **Hide** can be removed from both menu
presentations in a future change. Every command in this table is still
disabled in the current build.

| Priority | Menu and commands | Count | Rationale and scope |
| --- | --- | ---: | --- |
| **P1** | Local → Undo Last Commit | 1 | Common recovery after a local commit. Build on Reset with a preview of the target and an explicit choice of how to retain changes. Handle root, merge, and already-published commits deliberately. |
| **P1** | Remote → Rename | 1 | Completes remote management. Use the existing Manage Remotes flow and Git's remote rename operation. Refresh remote refs and upstream information after success. |
| **P2** | Remote → Fetch More, Set Depth | 2 | Deliver together for shallow repositories. Start with deepening history. Define how Set Depth handles history shortening and how the UI refreshes shallow boundaries. |
| **P2** | Branch → Bisect → Start, Good, Bad, Reset | 4 | Ship one recoverable workflow. Detect sessions started in the CLI, show the current revision and next action, and include Reset in the first release. |
| **P3** | Branch → Rebase Interactive From, Edit Commit Message, Squash, Edit Commit Author, Modify Commit, Split Commit | 6 | Build a shared interactive-rebase workflow first. Deliver message editing and squash after the todo editor and recovery controls, then author editing, amend, and split. Each operation needs preview and safe continuation or abort. |
| **Hide** | Branch → Rebase → Rebase To HEAD | 1 | Switching to the source branch and using Rebase HEAD To covers the common case when the original HEAD is available as a target. Revisit if users need to start from the selected branch without a separate checkout action. |
| **Hide** | Query → Blame, Investigate | 2 | File Log provides the available file-history entry point. Basic line attribution can be reconsidered as a separate feature. DeepGit perspectives remain out of scope. |
| **Hide** | Remote → Subtree → Add, Merge, Push, Reset, Split | 5 | Hide the entire submenu pending evidence of demand for subtree workflows. Revisit the commands together if that work is approved. |
| **Total** | **2 P1, 6 P2, 6 P3, 8 hide** | **22** | |

## Already in SannyGit

| Area | What works |
| --- | --- |
| Repository | Add or create, clone (clipboard URL/path prefill, persisted parent directory, streaming clone progress), search, close, Trust Repository (`safe.directory`) fix dialog, favorites section, bookmark rename, groups (add, rename, delete, reorder), move between groups, reveal in file manager, open in terminal, copy path, open in a new window |
| Worktrees | Add, remove, prune; local branches checked out in another worktree are marked, and checkout offers to open that worktree (in-place or in a new window) |
| Edit & View | SmartGit-style **Edit** menu (Filter Files, Select Committable Files, Select Directory, Select Repository Root, Copy Name/Path/Relative Path/Message/ID, Preferences) and **View** menu (Previous/Next Change, Refresh, Show Toolbar, Files from Subdirectories, Show Unversioned/Ignored/Only Staged/Rename Source, Enter Full Screen) |
| Working tree | Status, unified and side-by-side diff (ignore whitespace), stage and unstage whole files, hunk and line stage/unstage/discard in the diff, ignore and **Edit Ignore File**, move or rename, **Remove** (tracked) and **Delete** (untracked/ignored), commit and amend, staged-only commit, AI commit messages; directory grouping, staged/unstaged scope, file filter |
| Discard | Reviewed discard/remove/delete for one or more selected paths (each reviewed file up to 2 MiB); directories, submodule gitlinks, and conflicts outside an active merge are refused |
| Stash | Save all or selection (including untracked files), apply, pop, drop, rename entry, with preview; collapsible **Stashes** section inside the Branches panel (with dates, double-click preview/manage, and context menu) plus dedicated `Local` menu actions |
| History & Query | Journal graph, search over loaded commits, history window for a selected ref/commit/file, 500 commits per page, 10,000 loaded commits maximum; file log (`git rev-list --follow`); SmartGit-style **Query** menu (Open, Show Changes, Conflict Solver, context-aware Log) |
| Branches | Create (**Add Branch…**), switch (**Check Out…**), rename, delete local (merged or confirmed unmerged), remote, or tag; local branch menu and **Branch** menu: merge, cherry-pick, revert, rebase, fast-forward merge, continue/abort sequence, log, push, push to, reset, reset advanced, set/stop tracking, copy message and id |
| Tags | Lightweight tag without message; annotated tag when a message is entered (`tag.gpgSign` from Git config is honored, never forced on); checkout as detached HEAD, push, push to, delete, format patch |
| Merge | Create merge-commit, merge into the working tree, fast-forward and squash from the main merge dialog, abort, text conflict solver |
| Cherry-pick and revert | One commit from the journal, history window, or **Branch** menu; `preflight_apply_commit`; Continue, Skip, and Abort on the Changes banner (and Continue/Abort in **Branch** menu); revert of merge commits with parent choice |
| Rebase | Replay the current clean branch onto one selected commit; Continue, Skip, Abort, and Step on the Changes banner (Step requires a merge-backend rebase with a queued commit); text conflict solver while `Sequencing::Rebase` is active (no interactive rebase UI) |
| Commit menu / push up to | Log, merge, rebase, reset, push up to on tracked branch, check out, new branch, compare with HEAD, two-commit compare via comparison commit, cherry-pick, revert, copy message and id on journal and history commits |
| Reset | Reset and Reset Advanced from **Local** menu, remote branch, tag, journal commit, or local branch context |
| Remote | Fetch, **Fetch All**; pull with fast-forward merge or rebase; push of the reviewed branch tip (`--no-force` by default, or explicit reviewed `--force-with-lease` for non-fast-forward updates); **Push To…** and **Push Up To…**; **Synchronize…** (push first, then fast-forward or merge and push); set upstream from push or branch menu; **Add…**, **Delete…**, and **Properties…** opening the redesigned table-view Manage Remotes dialog with form-based actions |
| Git-Flow | **Branch → Git-Flow**: Light/Full naming, Start/Finish feature, release, hotfix, integrate develop, support branch, optional version tags, conflict solver integration |
| LFS | Install, track/untrack, lock, unlock, prune (**Local → LFS** and Changes context menu, availability-gated) |
| Submodule | Recursive clone; status lists gitlinks and can show changed files from initialized submodules; **Remote → Submodule** for Add wizard, Initialize/Synchronize with optional Pull, Deactivate, Deinit, Unregister, Reset, and redesigned table-view **Submodules…** dialog with single-row actions |
| Review | **Review** menu for GitHub.com remotes: **Create Pull Request…** (opens browser compare view), **Sync** (read-only open PR presence and latest Actions run), and **Configure…** (detected URL + optional per-repository token in system credential store) |
| Settings & AI | Light/dark themes, Classic/Modern style, **English and Russian** UI languages, customizable **Keyboard Shortcuts**, Git executable, date format, confirmation skips, structured application logging, repository and user Git config, external diff/merge tools; AI providers (ChatGPT/Copilot browser sign-in, OpenAI-compatible API, local server) with per-model and per-repository **Token usage** statistics |
| Application updates | **Not yet.** Version comes from `CARGO_PKG_VERSION`, with `+<commit>` when HEAD is not a Git tag (About, window title, log). No check-for-updates, download, or install flow |
| Tools & Conflict Solver | **Conflict Solver** for text conflicts during merge, cherry-pick, revert, and rebase: ours/theirs/recreate, 4 pane layouts (`Left + Merge`, `All` 3-way, `Merge + Right`, `Merge Below`), `Base Changes` view, direct Working Tree editing, Save & stage, External Merge launch, and **AI Solver** (LLM-powered resolution draft); SmartGit-style **Tools** menu (`Open File`, `Open in Explorer/Finder/File Manager`, `Open in Terminal`, `Reveal`, `Edit`, `Open in Git-Shell`, `Set/Unset Executable Flag`, `Format Patch`, `Apply Patch`, `Verify Database`, `Fast-Forward Merge`, `Git Version`, `Git-LFS Version`, `Git Config`) with reusable output dialog |

## Gap by SmartGit menu

Status means the SannyGit command, not a partial visual similarity.

### Repository

| SmartGit command | SannyGit |
| --- | --- |
| Add or Create, Clone, Search, Close, Settings, Edit Git Config | Present |
| Add / Remove / Prune Worktree | Present. Local branches checked out in another worktree are marked, and checkout offers to open that worktree |
| Mark as Favorite, Rename | Present. Persisted in repository preferences, with a collapsible Favorites section at the top of Repositories |
| Open in Terminal, Open in VS Code | Partial. Open in Terminal, Open in Git-Shell, Open in File Manager/Finder/Explorer, Reveal, Open File, and Edit (OS default) are present; there is no dedicated VS Code command |
| Select Obsolete Repositories | Absent |
| Group rename, delete, and reorder | Present. Groups can be renamed, deleted, moved up/down via menus, and reordered by dragging group headers |

### Edit and View

| SmartGit command | SannyGit |
| --- | --- |
| Filter Files | Present (`Edit → Filter Files`) |
| Select Committable Files, Select Directory, Select Repository Root | Present |
| Copy Name, Copy Path, Copy Relative Path, Copy Message, Copy ID | Present |
| Clear Output | Absent. The placeholder was removed from the Edit menu |
| Previous Change, Next Change, Refresh, Show Toolbar, Enter Full Screen | Present |
| Changes visibility filters (Subdirectories, Unversioned, Ignored, Only Staged, Rename Source vs Separate WT/Index, Unchanged, Assume Unchanged, Skip Worktree, Submodule Files) | Partial. Subdirectories, Unversioned, Ignored, Only Staged, Rename Source, Unchanged, Assume Unchanged, and Skip Worktree are available. Separate Working Tree and Index shows the Unstaged table above the Staged table, with a resizable divider and independent scrolling. Partially staged files appear in both. Show Files From Submodules includes changes in initialized submodules, including nested submodules, with diff previews and Index checkboxes that stage and unstage in the owning submodule |

### Local and Changes

| SmartGit command | SannyGit |
| --- | --- |
| Stage, Unstage, Commit, Ignore, Edit Ignore File | Present for whole files |
| Discard, Remove, Delete | Partial. Multiple selected files with review (per-file 2 MiB cap); Remove for tracked files and Delete for untracked/ignored files. Directories, submodule gitlinks, and conflicts outside an active merge are refused |
| Stash All / Selection / Apply / Rename / Drop | Present (plus pop), with a collapsible **Stashes** section in the Branches panel |
| Index Editor: stage, unstage, or discard a hunk, line, inner-line change, or selection | Hunk, line, row range, and text fragment actions in the working-tree diff and the standalone Index Editor's Changes tab. The editor displays HEAD, Index, and Working Tree in separate panes |
| Changes view: side by side, compact, whitespace, line endings, separate index and working tree | Side-by-side, compact layout, ignore-whitespace, line-ending markers and conversion, and separate index and working-tree areas in the diff panel; directory grouping and staged/unstaged scope. `Fix Case-Change…` stages case-only file name changes |
| Clean Working Tree | Implemented with Git preview, confirmation, and options for ignored files and untracked directories |
| Move or Rename | Present inside the repository from `Local` and changes context menu |
| Set or clear Assume Unchanged and Skip Worktree | Available for selected tracked files in Changes and the Local menu |
| Undo Last Commit | Absent (disabled stub; Amend exists) |
| Run Garbage Collector | Implemented with optional immediate pruning, aggressive optimization, and reflog and stash cleanup |

### Branch, rebase, and history rewriting

| SmartGit command | SannyGit |
| --- | --- |
| Add Branch, Check Out, Rename, Delete | Present. An unmerged local branch can be deleted after confirmation; `Branch → Delete…` also handles selected remote branches and tags. The current branch and worktree branches stay protected |
| Add Tag | Partial. Lightweight tag without message; annotated tag when a message is entered. Signed tags follow repository `tag.gpgSign`; SannyGit does not enable signing by itself |
| Merge: Create Merge-Commit, Merge to Working Tree | Present |
| Fast-Forward, Squash | Present in the main merge dialog (`merge::Mode`), on `Branch`/`Tools` **Fast-Forward Merge**, and when merging a tag |
| Rebase HEAD To a commit | Present for a clean branch onto one selected commit (`Branch → Rebase → Rebase HEAD To…`; `Rebase To HEAD…` is a disabled stub) |
| Edit Message | Present in Branch and commit context menus. Rewrites the selected commit and its descendants on the current local branch. |
| Rebase Interactive From, modify, split, squash, edit author | Absent (disabled stubs in `Branch`). Non-interactive rebase disables interactive options, autostash, and update-refs |
| Continue, Skip, Abort, Step during rebase, cherry-pick, or revert | Continue, Skip, and Abort on the Changes banner (and Continue/Abort in `Branch`); text conflict solver during those sequences. **Step** advances a merge-backend rebase by one queued commit. |
| Cherry-Pick, Revert | Present from `Branch`, journal, and history commit menus (optional confirmation under Preferences → General) |
| Reset, Reset Advanced | Present from `Local`, remote branch, tag, journal commit, and local branch menus |
| Set Tracked Branch, Stop Tracking | Present on `Branch` and the local branch context menu (also set upstream from push) |
| Git-Flow: feature, release, hotfix, support | Present. `Branch → Git-Flow` provides SmartGit-style Light and Full naming configuration (including remote and version-tag prefixes), Start/Finish for `feature`, `release`, and `hotfix`, `Integrate Develop`, `Start Support Branch`, optional lightweight version tags, and Conflict Solver integration |
| Local branch context menu: Merge, Rebase, Log, Push, Push To, Reset, Copy Message, Copy ID | Present |

### Remote

| SmartGit command | SannyGit |
| --- | --- |
| Fetch, Fetch All, Push, Push To, Add/Delete Remote, Properties (Manage Remotes) | Present. Push uses `--no-force` by default, with explicit reviewed `--force-with-lease` for non-fast-forward updates; `Add…`, `Delete…`, and `Properties…` open the table-view Manage Remotes dialog |
| Pull with merge | Present. Fast-forward when possible; otherwise a merge commit (uncommitted changes kept when incoming commits do not touch those files) |
| Pull with rebase | Present on the Pull dialog (requires a clean working tree) |
| Fetch More, Set Depth, Push Up To | Partial. `Push Up To…` is present from `Remote` and commit menus on tracked branches. `Fetch More…` and `Set Depth…` are disabled stubs |
| Synchronize as pull-then-push and push-then-pull | Partial. `Remote → Synchronize…` tries push first, then fast-forwards or merges and pushes if the branches diverged |
| Remote rename as a first-class command | Absent (disabled stub; fetch/push URLs can be edited in Manage Remotes) |
| Push to Gerrit | Absent (not a goal) |

### Query, journal, and log

| SmartGit command | SannyGit |
| --- | --- |
| Query: Open, Show Changes, Conflict Solver, Log | Present (`Query → Log` adapts to selected file, branch/tag, commit, or repository) |
| Log, graph, current branch and all branches | Present, with the load limits below |
| Journal: incoming, outgoing, and rewritten commits | Partial. Ahead/behind tracking exists; the journal does not color incoming, outgoing, or rewritten commits, and has no second comparison branch |
| Blame, Investigate | Absent (disabled stubs in `Query`) |
| Commit context menu: Log, Merge, Rebase, Reset, Reset Advanced, Push Up To, Copy Message, Copy ID | Journal and history menus group these actions with Cherry-Pick, Revert, Add Branch…, Add Tag…, and Use Message for Commit. Edit Message is available for commits on the current local branch. The history window also offers Check Out and comparisons. |
| Compare two commits, compare with HEAD, reveal commit | Partial. Compare with HEAD and two-commit compare (set comparison commit) are present. No **Reveal commit** command |
| File log | Present from `Query → Log` and the changes list (`open_file_log`) |
| Format Patch, Apply Patch | Present (`Tools → Format Patch` for selected commit or tag; `Tools → Apply Patch` with file picker) |
| Filter the graph by selected refs, recyclable commits | Absent |
| Drag a ref or a commit to rebase or merge | Absent |

### Tools, conflict solver, and AI

| SmartGit command | SannyGit |
| --- | --- |
| Preferences, themes, languages, Git executable, Git config | Present (`Edit → Preferences…` and toolbar Settings). Supports Light/Dark themes, Classic/Modern style, and **English / Russian** UI languages |
| External shell, file manager, executable flags, diagnostics (`Open File`, `Open in Explorer/Finder/File Manager`, `Open in Terminal`, `Reveal`, `Edit`, `Open in Git-Shell`, `Set/Unset Executable Flag`, `Verify Database`, `Git Version`, `Git-LFS Version`, `Git Config`) | Present in `Tools`, with a modal output dialog (copy, cancel for `git fsck`, scrollable output) |
| Conflict Solver (merge, rebase, cherry-pick, revert) | Partial. Ours, theirs, recreate, 4 pane layouts (`Left + Merge`, `All`, `Merge + Right`, `Merge Below`), `Base Changes` view, direct Working Tree editing, Save & stage, External Merge launch, and **AI Solver**. Inner-line apply, whitespace modes, and find are absent |
| External compare and merge tools | Present. Configured in Preferences → External Tools (command + placeholder arguments) and launched from Changes context menu, diff header, and Conflict Solver |
| Configurable keyboard shortcuts | Present in Preferences → Keyboard Shortcuts, with per-platform defaults and user overrides |
| Check for updates / in-app upgrade | Absent. Users rely on OS packages, GitHub Releases, or manual `build.sh --install` |
| AI commit message and AI conflict resolution | Present for ChatGPT/Copilot browser sign-in, OpenAI-compatible API, or local server, with per-model and per-repository token usage statistics |
| AI reword, explain commit, explain diff, stash description, Git Notes | Absent |
| Garbage collection, live output log panel, proxy, spellcheck | Partial. Manual garbage collection, a diagnostic output dialog, and a structured application log are available. The live output panel (`Clear Output`), proxy, and spellcheck are pending. |

### Submodule, subtree, LFS, bisect, review

| SmartGit menu | SannyGit |
| --- | --- |
| Submodule: add, initialize, synchronize, reset, deactivate, deinit, unregister, open | Partial. `Remote → Submodule` provides dedicated dialogs plus the table-view **Submodules…** manager (`Open`, `Add…`, `Initialize…`, `Synchronize…`, `More`). Parent Fetch/Pull do not recurse and `Show Files From Submodules` lists and previews changes in initialized submodules |
| Subtree: add, merge, push, reset, split | Absent (disabled stubs under `Remote → Subtree`) |
| LFS: install, track, lock, unlock, prune | Present. `Local → LFS` and the Changes **LFS** submenu: Install…, Track…, Lock, Unlock, Prune…, with availability-gated enablement |
| Bisect: start, good, bad, reset | Absent (disabled stubs under `Branch → Bisect`) |
| Review: pull requests, merge requests, comments, CI | Partial. GitHub.com `Review` menu: browser PR creation (`Create Pull Request…`), read-only `Sync` for open PR presence and latest Actions run, and `Configure…` for per-repo token storage |
| Git Notes | Absent. History reads with `--no-notes`; no Notes UI |
| Standard window: My History, feature flow, integrate main, favorite branches | Absent |

## Parity audit: mismatch and required work

This table compares **implemented** Working Tree behavior with SmartGit build
261056. It records what still differs and where to fix it. The **Gap by
SmartGit menu** section above should stay aligned when parity changes.

| Area | SmartGit | SannyGit today | Required work | Where |
| --- | --- | --- | --- | --- |
| Toolbar Log | Opens the Log window on HEAD | **Done:** `open_current_branch_log` on the current local branch (detached HEAD falls back to `open_head_log`) | — | Phase 1 |
| Repository favorites | Dedicated favorites list in the repositories UI | **Done:** collapsible Favorites section at the top of Repositories with bookmark rename persistence | — | Phase 5 |
| Repository groups | Rename, delete, reorder groups | **Done:** rename, delete, Move Up/Move Down menus, and drag-and-drop group header reordering | — | Phase 5 |
| Menu bar & shortcuts | SmartGit Working Tree menu bar and per-platform shortcuts | **Done:** 11 SmartGit-aligned menus (`src/menu/items.rs`), customizable per-platform shortcuts (`Settings → Keyboard Shortcuts`), and bundled font fallback for shortcut glyphs | 22 disabled placeholders are listed in the [menu inventory](#working-tree-menu-implementation) | Phase 5 complete for phase scope |
| Index Editor | Hunk, line, inner-line, and selection | Hunk, individual lines, Shift-click ranges, drag-selected text, and a standalone three-pane editor | — | Phase 2 complete |
| Changes view | Compact, line endings, index vs working tree, unchanged, skip-worktree | Grouping, scope, file filter, visibility toggles including unchanged and index flags, side-by-side, ignore-whitespace, compact layout, line-ending markers and conversion, and split index/working-tree diff | — | Phase 2 complete |
| Discard / Remove / Delete | Directories, submodules, conflicts outside an active merge | Multi-file discard/remove/delete with per-file 2 MiB cap; still refuses directories and submodule gitlinks | Extend for submodule paths or keep refusing (use Reset Submodule) | Phase 6 |
| Main Merge dialog | Fast-forward and squash beside create commit and merge to working tree | **Done:** Fast-Forward and Squash Merge in the main picker (`merge::Mode`) | Squash conflicts still use merge flow | Phase 3 |
| Rebase in progress | Continue, Skip, Abort, Step, conflict solver | **Done:** Continue, Skip, Abort, and Step on the Changes banner (Continue/Abort in `Branch`); `Sequencing::Rebase` enables Conflict Solver like merge | Richer rebase UI | Phase 3 |
| Cherry-pick / Revert | Confirm optional; Continue and Skip; revert merge with parent choice | **Done:** Continue/Skip on banner, optional confirmation, and merge-commit revert parent dialog | — | Phase 3 |
| Cherry-pick preflight | Same safety checks as merge | **Done:** `git::preflight_apply_commit` (including untracked collision checks when enabled) | — | Phase 3 |
| Commit menu parity | Checkout, new branch, compare with HEAD, compare two commits | **Done:** Check Out, New Branch…, Compare with HEAD, comparison commit and two-commit compare | Reveal commit if required for parity | Phase 3 |
| File history | File log from selection | **Done:** `Query → Log` and Changes context menu open a history window with `git rev-list --follow` | — | Phase 3 |
| Journal presentation | Incoming, outgoing, rewritten coloring; second comparison branch | Ahead/behind in status; plain graph | Color journal rows; optional comparison ref | Later UX, not in current phases |
| Remote fetch / push | Fetch All, Fetch More, Push To, Push Up To | **Done:** `Fetch All`, `Push To…`, `Push Up To…`, table-view Manage Remotes | `Fetch More…`, `Set Depth…`, first-class `Rename…` remote | Phase 4 / 6 |
| Pull | Merge or rebase pull | **Done:** FF merge or rebase on Pull dialog; clean-tree check for rebase | — | Phase 4 |
| Force push | Explicit reviewed non-FF push | **Done:** `--no-force` by default; explicit reviewed `--force-with-lease` against the reviewed remote OID in Push, Branch Push / Push To, and Push Up To | — | Phase 4 |
| Tools & Patches | Format/Apply Patch, shell/file manager, executable flags, diagnostics | **Done:** `Tools` menu commands, modal output dialog, and `Local → Run Garbage Collector…` | — | Phase 5 / 6 |
| Conflict Solver | Layouts, base view, save, inner-line, whitespace, find | **Partial:** 4 layouts, Base Changes, Save & stage, direct editing, External Merge, AI Solver | Inner-line apply, whitespace modes, find | Phase 5 extension |
| Annotated tags | Create annotated and signed tags | Annotated when message is set; signing follows `tag.gpgSign` only | Signed-tag UX if SmartGit parity requires explicit `-s`/`-u` | Phase 6 |
| Submodule | Full submodule window | Commands, confirmation dialogs, and table-view **Submodules…** manager | Parent Fetch/Pull recursion | Phase 6 |
| LFS | Install, track, lock, prune | **Done:** menus and dialogs | Status surfacing in Changes if gaps remain | Phase 6 |
| Git-Flow | Feature, release, hotfix, support | **Done:** `Branch → Git-Flow` | — | Shipped (listed in phase 6) |
| Review | Multi-provider PRs, comments, CI, merge | **Partial:** GitHub.com browser PR creation, read-only open PR + Actions sync, token config | Other providers, integrated PR list/comments, merge actions | Phase 7 |

### Phase completion notes (vs SmartGit)

| Phase | Delivered | Still missing for SmartGit parity |
| --- | --- | --- |
| 1 | Toolbar Log → history window; tag FF merge; copy tag message | — |
| 2 | Hunk, line, and fragment editing; standalone HEAD / Index / Working Tree editor; core changes view options + `Edit`/`View` menus; compact layout, line-ending markers and conversion, and split index/working-tree diff; multi-file discard/remove/delete; stash selection + Branches Stashes section; move/rename and case-only name fixes; edit ignore file; Changes visibility options, including unchanged and index flags; setting and clearing index flags | — |
| 3 | Journal/branch commit menus; cherry-pick/revert with banner; merge FF/squash; compare; file log; rebase Continue/Skip/Abort/Step + solver; optional cherry-pick/revert confirmation | Reveal commit |
| 4 | Pull merge/rebase; Fetch All; Push To / Push Up To; unmerged delete; force-with-lease; set/stop tracking; worktree checkout hint; table-view Manage Remotes | Fetch More; Set Depth; first-class remote Rename |
| 5 | Open in Terminal & full `Tools` menu + output dialog; favorites section; group reorder; external tools; customizable shortcuts; EN/RU i18n; Conflict Solver layouts & AI Solver; AI token usage stats | Conflict Solver inner-line/whitespace/find |
| 6 | LFS; Git-Flow; full Submodule commands + table manager; annotated tags (no forced signing); Clean Working Tree; manual garbage collection | Notes; bisect; interactive rebase; signed-tag workflow; recursive submodule fetch/pull |
| 7 | GitHub.com Review menu (`Create Pull Request…`, `Sync`, `Configure…`) | Other hosting providers, integrated PR lists/comments/merge, AI explain/reword, Standard window |
| 8 | — | Check for updates, release download, per-platform install or hand-off, release notes |

## Proposed order

Each phase should leave the current Working Tree usable. See the [menu
priorities](#priorities-for-the-24-disabled-commands) for proposed sequencing
and visibility decisions on disabled commands.

### 1. Commands the window already shows — **complete**

Wire or remove the disabled controls whose meaning is already clear.

- Toolbar Log opens the history window for the current branch (`open_current_branch_log`). **Implemented.**
- Repository favorite and rename of a bookmark. **Implemented** (persisted; favorites section in Repositories).
- Rename, delete, and reorder of a repository group. **Implemented** (header menus and drag-and-drop).
- Fast-Forward Merge on a tag via the merge confirmation. **Implemented.**
- Copy Message for a tag. **Implemented.**

Blame and Investigate are disabled and proposed for removal from the menu. Review commands are available for GitHub.com. Format Patch works on selected commits and tags via `Tools → Format Patch`.

### 2. Working-tree diff and file commands — **complete**

- Stage, unstage, and discard a hunk and a selected line from the diff. **Implemented.**
- Side-by-side and unified modes in the working-tree diff, plus ignore-whitespace. **Implemented.**
- Changes view options: group by directory, file filter (`Edit → Filter Files`), selection commands (`Select Committable Files`, `Select Directory`, `Select Repository Root`), visibility toggles (`Files from Subdirectories`, `Show Unversioned`, `Show Ignored`, `Show Only Staged`, `Show Rename Source`). **Implemented.**
- Discard, Remove (tracked), and Delete (untracked/ignored) for several selected files, with the review dialog. **Implemented** (per-file 2 MiB cap).
- Stash all or selection, rename/apply/pop/drop stash, and collapsible Stashes section in the Branches panel. **Implemented.**
- Move or rename a file inside the repository, and Edit Ignore File. **Implemented.**

Shift-click selects a range of changed rows within the staged or working-tree section. Stage, Unstage, and Discard use the selected rows.

Drag across changed text within a line in either diff layout to select a fragment. Stage, Unstage, and Discard apply the character changes touched by that selection.

The diff panel's Display menu offers denser rows and LF, CRLF, and missing-final-newline markers.

Files with both staged and unstaged changes show resizable Index and Working Tree areas in the diff panel, with independent scrolling and one active selection. View → Separate Working Tree and Index shows the Unstaged table above the Staged table. Each table scrolls independently, and the divider can be resized. A partially staged file appears in both tables. Select either row to see its corresponding diff.

Changes can include unchanged tracked files and files marked assume-unchanged or skip-worktree. Each category has an independent visibility toggle.

Fix Line-Endings converts selected files between LF and CRLF in the working tree.

Fix Case-Change stages the current on-disk spelling of selected names whose only change is letter case. Use the context menu on an unchanged tracked file if Git hides the rename.

Use the Changes context menu or Local to set and clear assume-unchanged or skip-worktree for selected tracked files.

Open Index Editor from Local or the Changes context menu to compare aligned HEAD, Index, and Working Tree versions for one file. Navigate or select highlighted blocks to stage, unstage, or discard from the comparison. The Changes tab supports line and fragment operations.

Local → Clean Working Tree previews the Git cleanup list before deletion. It defaults to ignored files and includes untracked directories.

### 3. Operations on commits — **complete for phase scope**

SmartGit starts these from the graph, the journal, and the branch menu.

- Context menu on journal commit and local branch: Log, Merge, Rebase, Reset, Reset Advanced, Push / Push To / Push Up To, Copy message, Copy id. **Implemented.** Log from the journal opens branch history on that commit. Push Up To fast-forwards the tracked remote up to that commit.
- Cherry-pick and revert with merge preflight. **Implemented** (`preflight_apply_commit`); Continue/Skip/Abort on the banner (Continue/Abort in `Branch`); revert merge parent dialog. Confirmation for other reverts and cherry-picks can be enabled in Preferences → General → Confirmations.
- Rebase Continue, Skip, Abort, and Step while a rebase is in progress; conflict solver for rebase. **Implemented.** Step resumes the current rebase and pauses after the next queued commit when more commits remain.
- Squash merge and fast-forward in the main merge dialog and `Branch`/`Tools` menus. **Implemented.**
- Compare the selected commit with HEAD, then compare two selected commits. **Implemented** (comparison commit).
- File history for the selected path. **Implemented** from `Query → Log` and the changes list.

Interactive rebase, reorder, modify, edit, and split stay in phase 6. Non-interactive rebase keeps refusing autostash and update-refs until interactive rebase has its own design.

### 4. Remote and branch safety — **complete**

- Pull option to rebase the local branch onto the fetched tip, with the same clean-tree check as Rebase. **Implemented.**
- Pull with merge when fast-forward is not possible. **Implemented.**
- Fetch All, Push To, Push Up To, Synchronize, and redesigned table-view Manage Remotes (`Add…`, `Delete…`, `Properties…`). **Implemented.**
- Delete of a local branch that is not merged, behind an explicit confirmation (plus remote branch and tag deletion). **Implemented.**
- Push of a reviewed non-fast-forward update only when the user chooses it, using `--force-with-lease`. **Implemented.**
- Set Tracked Branch and Stop Tracking from `Branch` and the local branch menu. **Implemented.**
- Mark a local branch checked out in another worktree and offer to open that worktree. **Implemented.**

### 5. Repository list, local tools, and desktop ergonomics — **complete**

- Open in Terminal, Open in Git-Shell, Open/Reveal in File Manager/Finder/Explorer, Open File, Edit, Set/Unset Executable Flag, Format/Apply Patch, Verify Database, and Git info dialogs (`Tools` menu). **Implemented.**
- Favorites section and persisted rename of a bookmark. **Implemented.**
- Group rename, delete, and reorder. **Implemented.**
- Optional external diff and merge tool in Preferences. **Implemented.**
- SmartGit-aligned menu bar, customizable per-platform keyboard shortcuts, English & Russian localization, Conflict Solver layouts & AI Solver, and AI token usage statistics. **Implemented.**
- Shortcut glyph fallback uses bundled Noto Sans Symbols 2, with Inter also available as a fallback on macOS and Linux. **Implemented.**
- Tab and Shift+Tab navigate the Working Tree controls and shared dialogs, skipping disabled controls and controls behind a modal. Focused repository rows can be opened with Enter. **Implemented.**
- On Windows, each main window shows its own repository name and path in the native title used by Task Manager, the taskbar, and Alt+Tab. **Implemented.**
- Add and Clone can assign a repository to a group. Clone rejects non-empty destinations and preserves the wizard state when a clone error is dismissed. **Implemented.**
- External Tools settings align the Command and Arguments fields for both diff and merge tools. **Implemented.**

### 6. Repository types SmartGit treats as normal Git — **in progress**

These are separate backends, each with its own tests.

- Submodule add, init, update, deinit, synchronize, deactivate, unregister, open, and reset of the gitlink, plus table-view **Submodules…** manager. **Implemented** (parent Fetch/Pull do not recurse; Discard refuses gitlinks, use Reset Submodule).
- Show Files From Submodules. **Implemented**. The parent view lists changed files and shows diffs for initialized submodules. Index checkboxes stage and unstage in each owning submodule. Other repository commands in the file context menu use the owning submodule’s working tree, index, and history. The parent Changes list remains open while the standard command dialogs are shown.
- Git LFS install, track, lock, unlock, prune. **Implemented.**
- Git Notes on a commit. **Not started** (history uses `--no-notes`).
- Bisect start, good, bad, and reset. **Not started** (disabled stubs in `Branch → Bisect`).
- Annotated tags without enabling `tag.gpgSign` by surprise. **Partial** (message → annotated; empty → lightweight).
- Interactive rebase, modify, split, squash, and edit author from a selected commit. **Not started** (disabled stubs in `Branch`).
- Git-Flow feature, release, hotfix, and support sequence. **Implemented** (shipped ahead of strict phase ordering).
- Clean Working Tree. **Implemented** with a read-only Git preview and explicit confirmation.
- Subtree add, merge, push, reset, split. **Deferred** (hide the disabled `Remote → Subtree` submenu pending demand).

### 7. Hosting and the Standard window — **started**

Review detects GitHub.com from the repository remote, opens the branch comparison in the browser (`Create Pull Request…`), and queries GitHub for open PR presence and the latest Actions run for the checked-out branch (`Sync`). `Configure…` shows the detected URL and manages an optional per-repository token in the system credential store. Other providers, integrated PR lists and comments, merge actions, and the Standard window remain open.

AI explain, reword, and stash descriptions belong with that decision as well. Commit-message generation and AI Conflict Solver already ship and use the configured AI provider (ChatGPT/Copilot browser sign-in, OpenAI-compatible API, or local server).

### 8. Application updates — **not started**

Ship a supported way to move from an installed build to a newer **release**
without relying on Git or manual file copy. This is **SannyGit release
management**, not SmartGit license or enterprise update servers (see [Not a
SannyGit goal](#not-a-sannygit-goal)).

**Scope (first release):**

- **Check for updates:** compare running `CARGO_PKG_VERSION` to a published
  manifest (GitHub Releases API or a small version JSON URL tied to CI tags).
  Entry points: **Help → Check for Updates**, optional control in **About**, and
  an opt-in background check (interval + “skip this version”).
- **Presentation:** show newer version, release date, and release notes (Markdown
  or plain text); distinguish stable vs pre-release if the feed exposes it.
- **Install per platform:**
  - **Windows:** download the signed installer or portable archive; run or hand
    off with UAC; relaunch after success.
  - **macOS:** open the signed `.dmg` / notarized package or deep-link to Releases
    when in-place replace is unsafe.
  - **Linux:** prefer distro packages when the feed lists `.deb` / `.rpm` /
    AppImage; otherwise open the release page or run a documented upgrade command.
- **Safety:** HTTPS only; verify checksum or signature where packaging already
  provides it; no update while a Git operation is in progress (`busy()`); respect
  “disable update check” in Preferences; no auto-update without explicit user
  consent.
- **Dev and CI:** skip or stub in debug/`cargo run` builds; wire release tags to
  the manifest (`docs/RELEASE_CHECKLIST.md`, shared `project-version` action).

**Out of scope for phase 8:** delta patches, multiple channels (beta/stable)
beyond a single optional pre-release flag, and unattended enterprise rollout.

## Not a SannyGit goal

These ship in this SmartGit build and do not belong on the Working Tree roadmap:

- DeepGit blame and origin perspectives
- License registration, on-premise license server, and SmartGit-style **private
  update server** for site-wide deployments (phase 8 targets **public GitHub
  Releases** and per-user consent, not a corporate push catalog)
- Jira commit templates and Gerrit push
- Heap dumps and the debug menu
- Spellcheck dictionaries and a built-in text editor
- Unattended mass rollout without user action (contrast with phase 8 opt-in
  upgrade)

## Limits that remain until their phase

- History search covers loaded commits only, with a 10,000 commit cap.
- Discard/Remove/Delete reviews at most 2 MiB per file; directories and submodule gitlinks are refused outside an active merge.
- Cherry-pick, revert, and rebase can be aborted, continued, or skipped from the Changes banner; the text conflict solver applies during merge, cherry-pick, revert, and `Sequencing::Rebase`. **Step** supports a merge-backend rebase with a queued commit. Rebase sessions started externally with `--apply` can still use Continue, Skip, and Abort.
- Ordinary push uses `--no-force`; rewriting remote history requires an explicit reviewed `--force-with-lease` push.
- Tags without a message are always lightweight; annotated tags require a message. Signing follows repository `tag.gpgSign` only.
- Supported interface languages are English and Russian.
