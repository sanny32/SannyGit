# SannyGit roadmap compared with SmartGit

Compared on 2026-11-22. Parity audit for implemented phases: 2026-11-23.
**Working Tree menu implementation and roadmap audited against source on 2026-12-22.**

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
| 1 | Wire Log toolbar, tag merge helpers, Blame & Investigate | **Complete** | 100% |
| 2 | Diff index editor, changes view, file actions | **Complete** | 100% |
| 3 | Commit/journal operations, sequence UI | **Complete** for phase scope | 100% |
| 4 | Pull, push safety, tracking, worktrees, remotes | **Complete** (including Fetch All, Push To, table-view Manage Remotes) | 100% |
| 5 | Repository list tools, external tools, SmartGit menus & shortcuts | **Complete** (all 171 menu entries wired) | 100% |
| 6 | Submodule, subtree, LFS, notes, bisect, interactive rebase, clean | **Complete** (Submodule + submodule files + recursive Fetch/Pull, Subtree, LFS, Git-Flow, Git Notes, signed tags `-s`/`-u`, Bisect, Interactive Rebase, Clean Working Tree) | 100% |
| 7 | Hosting Review, Standard window | **Complete** (Multi-provider Hosting Review for GitHub/GitLab/Bitbucket/Azure DevOps with integrated Pull Requests/Comments/Merge board + Standard Window with Favorite Branches, My History, and feature workflow) | 100% |
| 8 | In-app application updates | **Complete** (Check for Updates via GitHub Releases, release notes, SHA-256 verification, per-platform installer hand-off, opt-in daily background check, Skip This Version) | 100% |

**Phases 1–8 combined: 100%.**

See [Gap by SmartGit menu](#gap-by-smartgit-menu) for the comparison with
SmartGit and [Not a SannyGit goal](#not-a-sannygit-goal) for exclusions.
`docs/BACKLOG.md` tracks polish outside the proposed phases.

## Working Tree menu implementation

The shared menu catalog has **171 entries with handlers out of 171 (100%)**.
The count covers command rows at every submenu depth and excludes separators
and submenu headings. All menu entries across all 11 menus now have handlers;
no disabled placeholders remain.

| Menu | With handlers | Disabled placeholders | Pending commands |
| --- | ---: | ---: | --- |
| Repository | 15 | 0 | — |
| Edit | 11 | 0 | — |
| View | 16 | 0 | — |
| Remote | 26 | 0 | — |
| Local | 35 | 0 | — |
| Branch | 35 | 0 | — |
| Query | 6 | 0 | — |
| Tools | 16 | 0 | — |
| Review | 4 | 0 | — |
| Window | 5 | 0 | — |
| Help | 2 | 0 | — |
| **Total** | **171** | **0** | |

The native macOS menu and the in-window menu on Windows and Linux share the
catalog and dispatch rules. Commands with handlers can be disabled according
to selection and repository state. Review Pull Requests, Create Pull Request,
and Sync require a supported hosting remote (GitHub, GitLab, Bitbucket, or
Azure DevOps) and, for branch actions, a checked-out branch with a commit.
Configure is available for the selected repository. Git LFS availability and
operation-specific conditions gate LFS commands. Submodule Reset, Deactivate,
Deinit, and Unregister require a submodule target. The counts come from static
inspection of the catalog, dispatch, and availability rules.

## Already in SannyGit

| Area | What works |
| --- | --- |
| Repository | Add or create, clone (clipboard URL/path prefill, persisted parent directory, streaming clone progress), search, close, Trust Repository (`safe.directory`) fix dialog, favorites section, bookmark rename, groups (add, rename, delete, reorder), move between groups, reveal in file manager, open in terminal, copy path, open in a new window |
| Worktrees | Add, remove, prune; local branches checked out in another worktree are marked, and checkout offers to open that worktree (in-place or in a new window) |
| Edit & View | SmartGit-style **Edit** menu (Filter Files, Select Committable Files, Select Directory, Select Repository Root, Copy Name/Path/Relative Path/Message/ID, Preferences) and **View** menu (Previous/Next Change, Refresh, Show Toolbar, Files from Subdirectories, Show Unversioned/Ignored/Only Staged/Rename Source, Enter Full Screen) |
| Working tree | Status, unified and side-by-side diff (ignore whitespace), stage and unstage whole files, hunk and line stage/unstage/discard in the diff, ignore and **Edit Ignore File**, move or rename, **Remove** (tracked) and **Delete** (untracked/ignored), commit and amend, staged-only commit, AI commit messages; directory grouping, staged/unstaged scope, file filter |
| Discard | Reviewed discard/remove/delete for one or more selected paths (streaming SHA-256 verification without a file-size cap) and untracked directories; submodules are handled via `Remote → Submodule → Reset…` |
| Stash | Save all or selection (including untracked files), apply, pop, drop, rename entry, with preview; collapsible **Stashes** section inside the Branches panel (with dates, double-click preview/manage, and context menu) plus dedicated `Local` menu actions |
| History & Query | Journal graph (with incoming/outgoing/rewritten/recyclable markers, comparison ref, ref filtering, Reveal Commit, drag-and-drop Merge/Rebase), full-repository **Search Git** (`git log`), history window for a selected ref/commit/file (500 commits per page, 10,000-commit graph cap); file log (`git rev-list --follow`); SmartGit-style **Query** menu (Open, Show Changes, Conflict Solver, context-aware Log, **Blame**, **Investigate**) |
| Branches | Create (**Add Branch…**), switch (**Check Out…**), rename, delete local (merged or confirmed unmerged), remote, or tag; local branch menu and **Branch** menu: merge, cherry-pick, revert, rebase, fast-forward merge, continue/abort sequence, log, push, push to, reset, reset advanced, set/stop tracking, copy message and id |
| Tags | Lightweight tag without message; annotated tag when a message is entered; explicit **Sign tag (GPG / SSH)** (`-s`) and optional **Signing key** (`-u`) in Add Tag; checkout as detached HEAD, push, push to, delete, format patch |
| Merge | Create merge-commit, merge into the working tree, fast-forward and squash from the main merge dialog, abort, text conflict solver |
| Cherry-pick and revert | One commit from the journal, history window, or **Branch** menu; `preflight_apply_commit`; Continue, Skip, and Abort on the Changes banner (and Continue/Abort in **Branch** menu); revert of merge commits with parent choice |
| Rebase | Replay the current clean branch onto one selected commit (`Rebase HEAD To…` / `Rebase To HEAD…`) or run **Interactive Rebase** (reorder, squash, modify, split, edit message, edit author); Continue, Skip, Abort, and Step on the Changes banner (Step requires a merge-backend rebase with a queued commit); text conflict solver while `Sequencing::Rebase` is active |
| Commit menu / push up to | Log, merge, rebase, reset, push up to on tracked branch, check out, new branch, compare with HEAD, two-commit compare via comparison commit, cherry-pick, revert, copy message and id on journal and history commits |
| Reset | Reset and Reset Advanced from **Local** menu, remote branch, tag, journal commit, or local branch context |
| Remote | Fetch, **Fetch All**, **Fetch More…**, **Set Depth…** (deepen, set depth, or unshallow shallow repositories); pull with fast-forward merge or rebase; push of the reviewed branch tip (`--no-force` by default, or explicit reviewed `--force-with-lease` for non-fast-forward updates); **Push To…** and **Push Up To…**; **Synchronize…** (selectable **Push, then Pull** or **Pull, then Push**, fast-forwarding or merging and pushing if diverged); set upstream from push or branch menu; **Add…**, **Rename…**, **Delete…**, and **Properties…** opening the redesigned table-view Manage Remotes dialog with form-based actions |
| Git-Flow | **Branch → Git-Flow**: Light/Full naming, Start/Finish feature, release, hotfix, integrate develop, support branch, optional version tags, conflict solver integration |
| LFS | Install, track/untrack, lock, unlock, prune (**Local → LFS** and Changes context menu, availability-gated) |
| Submodule | Recursive clone; status lists gitlinks and can show changed files from initialized submodules; **Remote → Submodule** for Add wizard, Initialize/Synchronize with optional Pull, Deactivate, Deinit, Unregister, Reset, and redesigned table-view **Submodules…** dialog with single-row actions |
| Subtree | **Remote → Subtree** for **Add…**, **Merge…** (local merge and remote pull), **Push…**, **Reset…** (staged or committed with subtree trailers), and **Split…**, with detected subtree prefix, remote, and branch pickers |
| Review | Multi-provider **Review** menu (GitHub, GitLab, Bitbucket, Azure DevOps): **Pull Requests…** integrated board (PR/MR list, Open/Closed/All filter, descriptions, review comments, comment composer, Merge/Squash/Rebase for GitHub & GitLab), **Create Pull Request…** (browser compare view), **Sync** (open PR/MR + CI status), and **Configure…** (per-provider token in system credential store) |
| Standard Window | **Window → Standard Window**: Favorite Branches (pin/unpin & one-click checkout), **My History** (author-filtered commit log with search), feature workflow bar (**Start Feature…**, **Integrate Main**, Pull, Push, Pull Requests), and compact Local Changes with quick Commit |
| Settings & AI | Light/dark themes, Classic/Modern style, **English and Russian** UI languages, customizable **Keyboard Shortcuts**, Git executable, date format, confirmation skips, structured application logging, repository and user Git config, external diff/merge tools; AI providers (ChatGPT/Copilot browser sign-in, OpenAI-compatible API, local server) with per-model and per-repository **Token usage** statistics |
| Application updates | **Help → Check for Updates…**, **About** button, and opt-in daily background check (Preferences → General → Updates) against GitHub Releases over HTTPS; SemVer comparison, pre-release opt-in, Skip This Version, release notes viewer, SHA-256 verification against `SHA256SUMS`, and per-platform installer/package hand-off (Windows NSIS `.exe`, macOS `.dmg`, Linux `.AppImage`/`.deb`/`.rpm`, or browser fallback); blocked while Git operations are running and auto-check skipped in debug builds |
| Tools & Conflict Solver | **Conflict Solver** for text conflicts during merge, cherry-pick, revert, and rebase: ours/theirs/recreate, 4 pane layouts (`Left + Merge`, `All` 3-way, `Merge + Right`, `Merge Below`), `Base Changes` view, direct Working Tree editing, inner-line change highlighting and apply, whitespace modes (Exact / Ignore Changes / Ignore All + Show Whitespace), Find bar (`Ctrl+F` / `F3`), Save & stage, External Merge launch, and **AI Solver** (LLM-powered resolution draft); SmartGit-style **Tools** menu (`Open File`, `Open in Explorer/Finder/File Manager`, `Open in Terminal`, `Reveal`, `Edit`, `Open in Git-Shell`, `Set/Unset Executable Flag`, `Format Patch`, `Apply Patch`, `Verify Database`, `Fast-Forward Merge`, `Git Version`, `Git-LFS Version`, `Git Config`) with reusable output dialog |

## Gap by SmartGit menu

Status means the SannyGit command, not a partial visual similarity.

### Repository

| SmartGit command | SannyGit |
| --- | --- |
| Add or Create, Clone, Search, Close, Settings, Edit Git Config | Present |
| Add / Remove / Prune Worktree | Present. Local branches checked out in another worktree are marked, and checkout offers to open that worktree |
| Mark as Favorite, Rename | Present. Persisted in repository preferences, with a collapsible Favorites section at the top of Repositories |
| Open in Terminal, Open in VS Code | Present. `Tools → Open in Terminal`, `Tools → Open in VS Code`, and the Repositories `Open` submenu launch both directly alongside Git-Shell, File Manager, Reveal, Open File, and Edit |
| Select Obsolete Repositories | Present (`Repository → Select Obsolete Repositories…` scans listed repositories for missing folders or `.git` entries and removes selected entries from the list) |
| Group rename, delete, and reorder | Present. Groups can be renamed, deleted, moved up/down via menus, and reordered by dragging group headers |

### Edit and View

| SmartGit command | SannyGit |
| --- | --- |
| Filter Files | Present (`Edit → Filter Files`) |
| Select Committable Files, Select Directory, Select Repository Root | Present |
| Copy Name, Copy Path, Copy Relative Path, Copy Message, Copy ID | Present |
| Clear Output | Present (`Edit → Clear Output` and the live Output panel header clear the recorded Git command log; `View → Show Output Panel` toggles the live Output panel) |
| Previous Change, Next Change, Refresh, Show Toolbar, Enter Full Screen | Present |
| Changes visibility filters (Subdirectories, Unversioned, Ignored, Only Staged, Rename Source vs Separate WT/Index, Unchanged, Assume Unchanged, Skip Worktree, Submodule Files) | Present. Subdirectories, Unversioned, Ignored, Only Staged, Rename Source, Unchanged, Assume Unchanged, and Skip Worktree are available. Separate Working Tree and Index shows the Unstaged table above the Staged table, with a resizable divider and independent scrolling. Partially staged files appear in both. Show Files From Submodules includes changes in initialized submodules, including nested submodules, with diff previews and Index checkboxes that stage and unstage in the owning submodule |

### Local and Changes

| SmartGit command | SannyGit |
| --- | --- |
| Stage, Unstage, Commit, Ignore, Edit Ignore File | Present for whole files |
| Discard, Remove, Delete | Present. Multiple selected files with streaming SHA-256 review (no file-size cap) and untracked directories; Remove for tracked files and Delete for untracked/ignored files; submodules are handled via `Remote → Submodule → Reset…` |
| Stash All / Selection / Apply / Rename / Drop | Present (plus pop), with a collapsible **Stashes** section in the Branches panel |
| Index Editor: stage, unstage, or discard a hunk, line, inner-line change, or selection | Hunk, line, row range, and text fragment actions in the working-tree diff and the standalone Index Editor's Changes tab. The editor displays HEAD, Index, and Working Tree in separate panes |
| Changes view: side by side, compact, whitespace, line endings, separate index and working tree | Side-by-side, compact layout, ignore-whitespace, line-ending markers and conversion, and separate index and working-tree areas in the diff panel; directory grouping and staged/unstaged scope. `Fix Case-Change…` stages case-only file name changes |
| Clean Working Tree | Implemented with Git preview, confirmation, and options for ignored files and untracked directories |
| Move or Rename | Present inside the repository from `Local` and changes context menu |
| Set or clear Assume Unchanged and Skip Worktree | Available for selected tracked files in Changes and the Local menu |
| Undo Last Commit | Local → Undo Last Commit previews the parent and retains changes staged or unstaged. Root, merge, detached HEAD and commits visible in remote-tracking branches are protected. |
| Run Garbage Collector | Implemented with optional immediate pruning, aggressive optimization, and reflog and stash cleanup |

### Branch, rebase, and history rewriting

| SmartGit command | SannyGit |
| --- | --- |
| Add Branch, Check Out, Rename, Delete | Present. An unmerged local branch can be deleted after confirmation; `Branch → Delete…` also handles selected remote branches and tags. The current branch and worktree branches stay protected |
| Add Tag | Present. Lightweight tag without message; annotated tag when a message is entered; explicit **Sign tag (GPG / SSH)** (`-s`) and optional **Signing key** (`-u`) without enabling `tag.gpgSign` implicitly |
| Merge: Create Merge-Commit, Merge to Working Tree | Present |
| Fast-Forward, Squash | Present in the main merge dialog (`merge::Mode`), on `Branch`/`Tools` **Fast-Forward Merge**, and when merging a tag |
| Rebase HEAD To / Rebase To HEAD | Present for a clean branch (`Branch → Rebase → Rebase HEAD To…` and `Rebase To HEAD…`) |
| Edit Message / Edit Author | Present in Branch and commit context menus. Rewrites the selected commit and its descendants on the current local branch. |
| Rebase Interactive From, modify, split, squash | Present in `Branch` and commit context menus with todo editor, squash message editor, and Modify/Split pause workflows (Continue/Skip/Step/Abort). Non-interactive rebase disables interactive options, autostash, and update-refs |
| Continue, Skip, Abort, Step during rebase, cherry-pick, or revert | Continue, Skip, and Abort on the Changes banner (and Continue/Abort in `Branch`); text conflict solver during those sequences. **Step** advances a merge-backend rebase by one queued commit. |
| Cherry-Pick, Revert | Present from `Branch`, journal, and history commit menus (optional confirmation under Preferences → General) |
| Reset, Reset Advanced | Present from `Local`, remote branch, tag, journal commit, and local branch menus |
| Set Tracked Branch, Stop Tracking | Present on `Branch` and the local branch context menu (also set upstream from push) |
| Git-Flow: feature, release, hotfix, support | Present. `Branch → Git-Flow` provides SmartGit-style Light and Full naming configuration (including remote and version-tag prefixes), Start/Finish for `feature`, `release`, and `hotfix`, `Integrate Develop`, `Start Support Branch`, optional lightweight version tags, and Conflict Solver integration |
| Local branch context menu: Merge, Rebase, Log, Push, Push To, Pull, Reset, Copy Message, Copy ID | Present. **Pull…** is enabled on the checked-out branch. **Local Branches** and feature groups offer **Add Branch…** |

### Remote

| SmartGit command | SannyGit |
| --- | --- |
| Fetch, Fetch All, Push, Push To, Add/Delete Remote, Properties (Manage Remotes) | Present. Push uses `--no-force` by default, with explicit reviewed `--force-with-lease` for non-fast-forward updates; `Add…`, `Delete…`, and `Properties…` open the table-view Manage Remotes dialog. The Remote Branches header in the Branches panel offers the same Fetch, Fetch More, Pull, Push To, Rename, Delete, Copy URL, Set Depth, and Properties actions, directly for one remote and as a submenu per remote otherwise |
| Pull with merge | Present. Fast-forward when possible; otherwise a merge commit (uncommitted changes kept when incoming commits do not touch those files) |
| Pull with rebase | Present on the Pull dialog (requires a clean working tree) |
| Fetch More, Set Depth, Push Up To | Present. `Push Up To…` works from `Remote` and commit menus on tracked branches; `Fetch More…` (`--deepen`) and `Set Depth…` (`--depth` / `--unshallow`) manage shallow repository history from `Remote` |
| Synchronize as pull-then-push and push-then-pull | Present. `Remote → Synchronize…` supports both **Push, then Pull** and **Pull, then Push** (persisted in Preferences), fast-forwarding or merging and pushing if branches diverged |
| Remote rename as a first-class command | Present. `Remote → Rename…` opens the Rename form in Manage Remotes (`git remote rename`), refreshing refs, upstream tracking, and saved pull defaults |
| Push to Gerrit | Absent (not a goal) |

### Query, journal, and log

| SmartGit command | SannyGit |
| --- | --- |
| Query: Open, Show Changes, Conflict Solver, Log | Present (`Query → Log` adapts to selected file, branch/tag, commit, or repository) |
| Log, graph, current branch and all branches | Present, with the load limits below |
| Journal: incoming, outgoing, and rewritten commits | Present. Incoming, outgoing, rewritten, and recyclable commits are colored and badged in the graph and message column; supports a second comparison ref (`Compare in Journal` / `Show Auxiliary Branch`) with a removable header chip |
| Blame, Investigate | Present (`Query → Blame` / `Query → Investigate` and Changes context menu). Blame runs `git blame --porcelain` with parent-revision navigation (Back/Forward/Working Tree), whitespace/move options, line filtering, and commit details. Investigate traces line ranges (`-L`), text pickaxe (`-S`), regex (`-G`), and symbols (`-L :sym:`) with unified diff patches and cross-links to Blame and Log |
| Commit context menu: Log, Merge, Rebase, Reset, Reset Advanced, Push Up To, Copy Message, Copy ID | Journal and history menus group these actions with Cherry-Pick, Revert, Add Branch…, Add Tag…, and Use Message for Commit. Edit Message is available for commits on the current local branch. The history window also offers Check Out and comparisons. |
| Compare two commits, compare with HEAD, reveal commit | Present. Compare with HEAD, two-commit compare (set comparison commit), and **Reveal Commit…** (`Ctrl+G` / Journal View menu / Branches `Reveal in Journal`) |
| File log | Present from `Query → Log` and the changes list (`open_file_log`) |
| Format Patch, Apply Patch | Present (`Tools → Format Patch` for selected commit or tag; `Tools → Apply Patch` with file picker) |
| Filter the graph by selected refs, recyclable commits | Present. **Filter by Refs** submenu and Branches `Filter Journal by Ref` filter the graph to chosen branches/tags; **Show Recyclable Commits** includes unreachable reflog commits |
| Drag a ref or a commit to rebase or merge | Present. Dragging a branch/tag onto another branch or a commit onto another commit opens a Merge / Rebase confirmation flow |

### Tools, conflict solver, and AI

| SmartGit command | SannyGit |
| --- | --- |
| Preferences, themes, languages, Git executable, Git config | Present (`Edit → Preferences…` and toolbar Settings). Supports Light/Dark themes, Classic/Modern style, and **English / Russian** UI languages |
| External shell, file manager, executable flags, diagnostics (`Open File`, `Open in Explorer/Finder/File Manager`, `Open in Terminal`, `Reveal`, `Edit`, `Open in Git-Shell`, `Set/Unset Executable Flag`, `Verify Database`, `Git Version`, `Git-LFS Version`, `Git Config`) | Present in `Tools`, with a modal output dialog (copy, cancel for `git fsck`, scrollable output) |
| Conflict Solver (merge, rebase, cherry-pick, revert) | Present. Ours, theirs, recreate, 4 pane layouts (`Left + Merge`, `All`, `Merge + Right`, `Merge Below`), `Base Changes` view, direct Working Tree editing, inner-line apply, whitespace modes (ignore/show whitespace), Find (`Ctrl+F`), Save & stage, External Merge launch, and **AI Solver** |
| External compare and merge tools | Present. Configured in Preferences → External Tools (command + placeholder arguments) and launched from Changes context menu, diff header, and Conflict Solver |
| Configurable keyboard shortcuts | Present in Preferences → Keyboard Shortcuts, with per-platform defaults and user overrides |
| Check for updates / in-app upgrade | Present (`Help → Check for Updates…`, About button, opt-in daily background check, release notes, SHA-256 verification, per-platform installer hand-off) |
| AI commit message and AI conflict resolution | Present for ChatGPT/Copilot browser sign-in, OpenAI-compatible API, or local server, with per-model and per-repository token usage statistics |
| AI reword, explain commit, explain diff, stash description | Present. AI Reword in Edit Commit Message, AI Explain Commit in Journal/History, AI Explain Diff in the Diff header, and AI Stash Description in Save Stash |
| Garbage collection, live output log panel, proxy, spellcheck | Present (excluding spellcheck, which is not a SannyGit goal). Manual garbage collection, a diagnostic output dialog, a live **Output** log panel (`View → Show Output Panel`, `Edit → Clear Output`), structured application logging, and **Proxy** settings (`Preferences → Git → Proxy`) are available |

### Submodule, subtree, LFS, bisect, review

| SmartGit menu | SannyGit |
| --- | --- |
| Submodule: add, initialize, synchronize, reset, deactivate, deinit, unregister, open | Present. `Remote → Submodule` provides dedicated dialogs plus the table-view **Submodules…** manager (`Open`, `Add…`, `Initialize…`, `Synchronize…`, `More`). Parent Fetch/Pull support optional `Recurse into submodules`, and `Show Files From Submodules` lists and previews changes in initialized submodules |
| Subtree: add, merge, push, reset, split | Present. `Remote → Subtree` provides Add…, Merge… (local merge and remote pull), Push…, Reset… (staged or committed with subtree trailers), and Split… |
| LFS: install, track, lock, unlock, prune | Present. `Local → LFS` and the Changes **LFS** submenu: Install…, Track…, Lock, Unlock, Prune…, with availability-gated enablement |
| Bisect: start, good, bad, reset | Present under `Branch → Bisect` and Changes banner (detects CLI-started bisect sessions as well) |
| Review: pull requests, merge requests, comments, CI | Present. Multi-provider `Review` menu (GitHub, GitLab, Bitbucket, Azure DevOps): integrated **Pull Requests…** window (list, filter, comments, post comment, Merge/Squash/Rebase on GitHub & GitLab; browser fallback on Bitbucket & Azure DevOps), **Create Pull Request…**, **Sync** (PR/MR + CI), and **Configure…** |
| Git Notes | Present (`Git Note…` on Journal and History commit context menus: read, add/edit, and remove notes via `git notes show/add -f/remove` without rewriting commit history) |
| Standard window: My History, feature flow, integrate main, favorite branches | Present (`Window → Standard Window`: Favorite Branches, My History filter, Start Feature, Integrate Main, Pull/Push/Pull Requests, and compact Local Changes) |

## Parity audit: mismatch and required work

This table compares **implemented** Working Tree behavior with SmartGit build
261056. It records what still differs and where to fix it. The **Gap by
SmartGit menu** section above should stay aligned when parity changes.

| Area | SmartGit | SannyGit today | Required work | Where |
| --- | --- | --- | --- | --- |
| Toolbar Log | Opens the Log window on HEAD | **Done:** `open_current_branch_log` on the current local branch (detached HEAD falls back to `open_head_log`) | — | Phase 1 |
| Repository favorites | Dedicated favorites list in the repositories UI | **Done:** collapsible Favorites section at the top of Repositories with bookmark rename persistence | — | Phase 5 |
| Repository groups | Rename, delete, reorder groups | **Done:** rename, delete, Move Up/Move Down menus, and drag-and-drop group header reordering | — | Phase 5 |
| Menu bar & shortcuts | SmartGit Working Tree menu bar and per-platform shortcuts | **Done:** 11 SmartGit-aligned menus (`src/menu/items.rs`), customizable per-platform shortcuts (`Settings → Keyboard Shortcuts`), and bundled font fallback for shortcut glyphs | — (all 171 menu entries have handlers) | Phase 5 complete for phase scope |
| Index Editor | Hunk, line, inner-line, and selection | Hunk, individual lines, Shift-click ranges, drag-selected text, and a standalone three-pane editor | — | Phase 2 complete |
| Changes view | Compact, line endings, index vs working tree, unchanged, skip-worktree | Grouping, scope, file filter, visibility toggles including unchanged and index flags, side-by-side, ignore-whitespace, compact layout, line-ending markers and conversion, and split index/working-tree diff | — | Phase 2 complete |
| Discard / Remove / Delete | Directories, submodules, conflicts outside an active merge | **Done:** multi-file discard/remove/delete with streaming SHA-256 (no size cap) and untracked directory support; submodules use `Reset Submodule` | — | Phase 6 |
| Main Merge dialog | Fast-forward and squash beside create commit and merge to working tree | **Done:** Fast-Forward and Squash Merge in the main picker (`merge::Mode`), including squash conflict handling and Changes banner controls | — | Phase 3 |
| Rebase in progress | Continue, Skip, Abort, Step, conflict solver | **Done:** Continue, Skip, Abort, and Step on the Changes banner with active rebase branch/step/commit details (Continue/Abort in `Branch`); `Sequencing::Rebase` enables Conflict Solver like merge | — | Phase 3 |
| Cherry-pick / Revert | Confirm optional; Continue and Skip; revert merge with parent choice | **Done:** Continue/Skip on banner, optional confirmation, and merge-commit revert parent dialog | — | Phase 3 |
| Cherry-pick preflight | Same safety checks as merge | **Done:** `git::preflight_apply_commit` (including untracked collision checks when enabled) | — | Phase 3 |
| Commit menu parity | Checkout, new branch, compare with HEAD, compare two commits | **Done:** Check Out, New Branch…, Compare with HEAD, comparison commit, two-commit compare, and **Reveal Commit…** | — | Phase 3 |
| File history | File log from selection | **Done:** `Query → Log` and Changes context menu open a history window with `git rev-list --follow` | — | Phase 3 |
| Journal presentation | Incoming, outgoing, rewritten coloring; second comparison branch | **Done:** incoming/outgoing/rewritten/recyclable coloring and markers, comparison ref (`Compare in Journal` / `Show Auxiliary Branch`), ref filtering, Reveal Commit, and drag-and-drop Merge/Rebase | — | Done |
| Remote fetch / push | Fetch All, Fetch More, Set Depth, Push To, Push Up To, Rename | **Done:** `Fetch All`, `Fetch More…`, `Set Depth…`, `Push To…`, `Push Up To…`, and table-view Manage Remotes including `Rename…` | — | Phase 4 |
| Pull | Merge or rebase pull | **Done:** FF merge or rebase on Pull dialog; clean-tree check for rebase | — | Phase 4 |
| Force push | Explicit reviewed non-FF push | **Done:** `--no-force` by default; explicit reviewed `--force-with-lease` against the reviewed remote OID in Push, Branch Push / Push To, and Push Up To | — | Phase 4 |
| Tools & Patches | Format/Apply Patch, shell/file manager, executable flags, diagnostics | **Done:** `Tools` menu commands, modal output dialog, and `Local → Run Garbage Collector…` | — | Phase 5 / 6 |
| Conflict Solver | Layouts, base view, save, inner-line, whitespace, find | **Done:** 4 layouts, Base Changes, Save & stage, direct editing, inner-line apply, whitespace modes, Find, External Merge, AI Solver | — | Phase 5 extension |
| Annotated tags | Create annotated and signed tags | **Done:** lightweight/annotated plus explicit `Sign tag (GPG / SSH)` (`-s`) and optional `Signing key` (`-u`) in Add Tag | — | Phase 6 |
| Submodule | Full submodule window | **Done:** commands, confirmation dialogs, table-view **Submodules…** manager, and optional `Recurse into submodules` on Fetch and Pull | — | Phase 6 |
| LFS | Install, track, lock, prune | **Done:** menus, dialogs, and LFS status surfacing in Changes | — | Phase 6 |
| Git-Flow | Feature, release, hotfix, support | **Done:** `Branch → Git-Flow` | — | Shipped (listed in phase 6) |
| Review | Multi-provider PRs, comments, CI, merge | **Done:** GitHub, GitLab, Bitbucket, and Azure DevOps detection; integrated PR/MR list, comments, and Merge/Squash/Rebase for GitHub & GitLab; browser compare & token config | — | Phase 7 |

### Phase completion notes (vs SmartGit)

| Phase | Delivered | Still missing for SmartGit parity |
| --- | --- | --- |
| 1 | Toolbar Log → history window; tag FF merge; copy tag message | — |
| 2 | Hunk, line, and fragment editing; standalone HEAD / Index / Working Tree editor; core changes view options + `Edit`/`View` menus; compact layout, line-ending markers and conversion, and split index/working-tree diff; multi-file discard/remove/delete; stash selection + Branches Stashes section; move/rename and case-only name fixes; edit ignore file; Changes visibility options, including unchanged and index flags; setting and clearing index flags | — |
| 3 | Journal/branch commit menus; cherry-pick/revert with banner; merge FF/squash; compare; file log; rebase Continue/Skip/Abort/Step + solver; optional cherry-pick/revert confirmation; Reveal Commit | — |
| 4 | Pull merge/rebase; Fetch All, Fetch More, Set Depth; Push To / Push Up To; unmerged delete; force-with-lease; set/stop tracking; worktree checkout hint; table-view Manage Remotes (including Rename) | — |
| 5 | Open in Terminal & full `Tools` menu + output dialog; favorites section; group reorder; external tools; customizable shortcuts; EN/RU i18n; Conflict Solver layouts, inner-line apply, whitespace modes, Find & AI Solver; AI token usage stats | — |
| 6 | LFS; Git-Flow; full Submodule commands + table manager + recursive Fetch/Pull; Subtree (Add, Merge, Push, Reset, Split); annotated & signed tags (`-s`/`-u`); Git Notes (`Git Note…`); Clean Working Tree; manual garbage collection; Bisect (Start/Good/Bad/Reset); Rebase To HEAD; Interactive Rebase, Squash, Modify, Split, Edit Message, Edit Author | — |
| 7 | Multi-provider Review (GitHub, GitLab, Bitbucket, Azure DevOps), integrated Pull Requests/Comments/Merge board (`Review → Pull Requests…`), `Create Pull Request…`, `Sync`, `Configure…`, `Window → Standard Window` (Favorite Branches, My History, feature workflow), and AI Reword / Explain Commit / Explain Diff / Stash Description | — |
| 8 | `Help → Check for Updates…`, About button, opt-in daily background check, SemVer & pre-release support, release notes, HTTPS-only download with `SHA256SUMS` verification, per-platform installer/package hand-off, Skip This Version, busy-state guard | — |

## Proposed order

Each phase leaves the current Working Tree usable. All 8 proposed phases are
complete.

### 1. Commands the window already shows — **complete**

Wire or remove the disabled controls whose meaning is already clear.

- Toolbar Log opens the history window for the current branch (`open_current_branch_log`). **Implemented.**
- Repository favorite and rename of a bookmark. **Implemented** (persisted; favorites section in Repositories).
- Rename, delete, and reorder of a repository group. **Implemented** (header menus and drag-and-drop).
- Fast-Forward Merge on a tag via the merge confirmation. **Implemented.**
- Copy Message for a tag. **Implemented.**

Blame and Investigate are implemented under `Query` and the Changes context menu. Review commands support GitHub, GitLab, Bitbucket, and Azure DevOps. Format Patch works on selected commits and tags via `Tools → Format Patch`.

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
- Fetch All, Fetch More, Set Depth, Push To, Push Up To, Synchronize, and redesigned table-view Manage Remotes (`Add…`, `Rename…`, `Delete…`, `Properties…`). **Implemented.**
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

### 6. Repository types SmartGit treats as normal Git — **complete**

These are separate backends, each with its own tests.

- Submodule add, init, update, deinit, synchronize, deactivate, unregister, open, and reset of the gitlink, plus table-view **Submodules…** manager and optional recursive Fetch/Pull (`--recurse-submodules=on-demand` / `submodule.recurse=true`). **Implemented** (Discard refuses gitlinks, use Reset Submodule).
- Show Files From Submodules. **Implemented**. The parent view lists changed files and shows diffs for initialized submodules. Index checkboxes stage and unstage in each owning submodule. Other repository commands in the file context menu use the owning submodule’s working tree, index, and history. The parent Changes list remains open while the standard command dialogs are shown.
- Git LFS install, track, lock, unlock, prune. **Implemented.**
- Git Notes on a commit. **Implemented** (`Git Note…` on Journal and History commit context menus: `git notes show`, `add -f`, `remove`).
- Bisect start, good, bad, and reset. **Implemented** (`Branch → Bisect` and Changes banner).
- Annotated and signed tags (`-s` / `-u`) without enabling `tag.gpgSign` by surprise. **Implemented** (Add Tag dialog supports lightweight, annotated, and explicit signed tags with optional signing key).
- Interactive rebase, modify, split, squash, and edit author from a selected commit. **Implemented** (`Branch` and Journal commit menus).
- Git-Flow feature, release, hotfix, and support sequence. **Implemented** (shipped ahead of strict phase ordering).
- Clean Working Tree. **Implemented** with a read-only Git preview and explicit confirmation.
- Subtree add, merge, push, reset, split. **Implemented** (`Remote → Subtree`: Add…, Merge…, Push…, Reset…, Split…).

### 7. Hosting and the Standard window — **complete**

Review supports GitHub, GitLab, Bitbucket, and Azure DevOps remotes. `Review → Pull Requests…` opens an integrated PR/MR board with state filtering (`Open` / `Closed` / `All`), PR descriptions, review comments, comment posting, and `Merge` / `Squash` / `Rebase` actions for GitHub and GitLab (with browser hand-off for Bitbucket and Azure DevOps). `Create Pull Request…` opens the provider's branch comparison page, `Sync` checks open PR/MR and CI status, and `Configure…` manages per-repository tokens in the system credential store.

`Window → Standard Window` provides a streamlined SmartGit-style view with **Favorite Branches**, **My History** (filtered by repository Git author), a feature workflow toolbar (**Start Feature…**, **Integrate Main**, Pull, Push, Pull Requests), and compact Local Changes with quick Commit.

AI commit-message generation, AI Conflict Solver, AI Reword (in Edit Commit Message), AI Explain Commit (in Journal/History), AI Explain Diff (in Diff header), and AI Stash Description (in Save Stash) all ship and use the configured AI provider (ChatGPT/Copilot browser sign-in, OpenAI-compatible API, or local server).

### 8. Application updates — **complete**

`Help → Check for Updates…`, the **Check for Updates…** button in **About**, and
an opt-in daily background check (**Preferences → General → Updates**) compare
the running `CARGO_PKG_VERSION` against GitHub Releases over HTTPS. The Software
Update dialog shows release notes, release date, pre-release badge, and detected
platform package (`.exe` installer on Windows, `.dmg` on macOS, `.AppImage` /
`.deb` / `.rpm` on Linux, or browser hand-off). Downloads enforce HTTPS even
across redirects, verify `SHA256SUMS` when published alongside the release,
refuse to install while a Git operation is running (`busy()`), support **Skip
This Version**, and skip automatic startup checks in debug builds.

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

## Current limits

- History graph loads 500 commits per page (10,000-commit graph cap), while **Search Git** searches the full repository history via `git log`.
- Discard/Remove/Delete verifies files of any size via streaming SHA-256 and supports untracked directories; submodules are handled via `Remote → Submodule → Reset…`.
- Cherry-pick, revert, squash merge, and rebase can be aborted, continued, or skipped from the Changes banner (with active rebase branch/step/commit details); the text conflict solver applies during merge, squash merge, cherry-pick, revert, and `Sequencing::Rebase`. **Step** supports a merge-backend rebase with a queued commit. Rebase sessions started externally with `--apply` can still use Continue, Skip, and Abort.
- Ordinary push uses `--no-force`; rewriting remote history requires an explicit reviewed `--force-with-lease` push.
- Tags without a message are lightweight unless signed; annotated tags require a message. Explicit signing (`-s` / `-u`) is available in Add Tag without enabling `tag.gpgSign` implicitly.
- Supported interface languages are English and Russian.
