# SannyGit roadmap compared with SmartGit

Compared on 2026-11-22. Parity audit for implemented phases: 2026-11-23.
**Gap tables, phase notes, and limits synced with source on 2026-11-30.**

The reference is the installed application `/Applications/SmartGit.app`,
build 261056, dated 2026-09-29. Command names come from the English catalog
`i18n/messages.pot` inside `Contents/Resources/Java/smartgit.jar`. SannyGit
status comes from the current source, chiefly `src/menu.rs` and the panels
under `src/ui/`.

SannyGit follows SmartGit's Working Tree window: toolbar, repositories,
branches, changes, diff, commit, journal, status bar. The Log window in
SmartGit is a separate history window. SannyGit has a Journal plus a history
window opened from a branch or tag. SmartGit's Standard window, DeepGit,
hosting-provider review, and license tooling are recorded here and are not
the next Working Tree work.

This file is a comparison and a proposed order of work. It is not an
instruction to implement every phase.

## Progress summary

Rough completion of the **proposed phases** below (not full SmartGit menu
parity). Phase 7 starts only as an explicit project decision.

| Phase | Focus | Status | ~done |
| --- | --- | --- | ---: |
| 1 | Wire Log toolbar, tag merge helpers | **Complete** | 100% |
| 2 | Diff index editor, changes view, file actions | **Complete** for phase scope; SmartGit diff extras remain | 95% |
| 3 | Commit/journal operations, sequence UI | **Mostly complete** (optional cherry-pick/revert confirm; no rebase **Step**) | 92% |
| 4 | Pull, push safety, tracking, worktrees | **Complete** | 100% |
| 5 | Repository list tools, external diff/merge | **Complete** | 100% |
| 6 | Submodule, LFS, notes, bisect, interactive rebase, clean | **In progress** (LFS, Git-Flow and submodule commands ship) | 45% |
| 7 | Hosting Review, Standard window | **Started** with GitHub.com Review commands | — |

**Phases 1–6 combined (~equal weight): ~88%.** Including phase 7 in the
denominator: **~75%.**

**SmartGit Working Tree menu parity** (Present = 1, Partial ≈ 0.5, Absent = 0
over the gap tables): **~63%**. Deliberate exclusions live under
[Not a SannyGit goal](#not-a-sannygit-goal).

`docs/BACKLOG.md` is polish outside this ordering and is not counted above.

## Already in SannyGit

| Area | What works |
| --- | --- |
| Repository | Add or create, clone, search, close, favorites section, bookmark rename, groups (add, rename, delete, reorder), move between groups, reveal in the file manager, open in terminal, copy path, open in a new window |
| Worktrees | Add, remove, prune; local branches checked out in another worktree are marked, and checkout offers to open that worktree (in-place or in a new window) |
| Working tree | Status, unified and side-by-side diff (ignore whitespace), stage and unstage whole files, hunk and line stage/unstage/discard in the diff, ignore, commit and amend, staged-only commit, OpenAI-compatible commit messages; directory grouping, staged/unstaged scope, show ignored |
| Discard | Reviewed discard for one or more selected paths (each reviewed file up to 2 MiB); directories, submodule gitlinks, and conflicts outside an active merge are refused |
| Stash | Save (including untracked files), apply, pop, drop, stash selection, rename entry, with a preview |
| History | Journal graph, search over loaded commits, history window for a selected ref, 500 commits per page, 10,000 loaded commits maximum; file log (`git rev-list --follow`) from the changes list |
| Branches | Create, switch, rename, delete merged branches or unmerged after confirmation; local branch menu: merge, rebase, log, push, reset, reset advanced, set/stop tracking, copy message and id |
| Tags | Lightweight tag without message; annotated tag when a message is entered (`tag.gpgSign` from Git config is honored, never forced on); checkout as detached HEAD, push, push to, delete |
| Merge | Create merge-commit, merge into the working tree, fast-forward and squash from the main merge dialog, abort, text conflict solver |
| Cherry-pick and revert | One commit from the journal or history window; `preflight_apply_commit`; Continue, Skip, and Abort on the Changes banner; revert of merge commits with parent choice |
| Rebase | Replay the current clean branch onto one selected commit; Continue, Skip, and Abort on the Changes banner; text conflict solver while `Sequencing::Rebase` is active (no interactive rebase UI) |
| Commit menu / push up to | Log, merge, rebase, reset, push up to on tracked branch, check out, new branch, compare with HEAD, two-commit compare via comparison commit, cherry-pick, revert, copy message and id on journal and history commits |
| Reset | Reset and Reset Advanced from remote branch, tag, journal commit, or local branch context |
| Remote | Fetch; pull with fast-forward merge or rebase; push of the reviewed branch tip (`--no-force` by default, or explicit reviewed `--force-with-lease` for non-fast-forward updates); push of a selected tag; sync as push then fast-forward pull; set upstream from push or branch menu; add, edit, and remove repository-local remotes |
| Git-Flow | Branch → Git-Flow: Light/Full naming, Start/Finish feature, release, hotfix, integrate develop, support branch, optional version tags, conflict solver integration |
| LFS | Install, track/untrack, lock, unlock, prune (menus and dialogs, availability-gated) |
| Submodule | Recursive clone; status lists gitlinks; **Remote → Submodule** for the Add wizard, Initialize/Synchronize with optional Pull, Deactivate, Deinit, Unregister, Reset, and repository selection/open |
| Settings | Light and dark themes, Git executable, date format, confirmation skips, repository and user Git config, external diff and merge tools |
| Tools | Conflict solver for text conflicts (ours, theirs, recreate) during merge, cherry-pick, revert, and rebase |

## Gap by SmartGit menu

Status means the SannyGit command, not a partial visual similarity.

### Repository

| SmartGit command | SannyGit |
| --- | --- |
| Add or Create, Clone, Search, Close, Settings, Edit Git Config | Present |
| Add / Remove / Prune Worktree | Present. Local branches checked out in another worktree are marked, and checkout offers to open that worktree |
| Mark as Favorite, Rename | Present. Persisted in repository preferences, with a collapsible Favorites section at the top of Repositories |
| Open in Terminal, Open in VS Code | Open in Terminal is present (launches the system terminal at the repository folder). There is no editor command |
| Select Obsolete Repositories | Absent |
| Group rename, delete, and reorder | Present. Groups can be renamed, deleted, moved up/down via menus, and reordered by dragging group headers |

### Local and Changes

| SmartGit command | SannyGit |
| --- | --- |
| Stage, Unstage, Commit, Ignore | Present for whole files |
| Discard | Partial. Multiple selected files with review, each file up to 2 MiB. Directories, submodule gitlinks, and conflicts outside an active merge are refused |
| Stash All / Apply / Drop | Present, together with pop |
| Stash Selection, Rename Stash | Present |
| Index Editor: stage, unstage, or discard a hunk, line, inner-line change, or selection | Partial. Hunk and line stage, unstage, and discard in the working-tree diff. Inner-line and intra-line selection are absent |
| Changes view: side by side, compact, whitespace, line endings, recursive directories, separate index and working tree, show unchanged, ignored, or skipped files | Partial. Side-by-side and ignore-whitespace in the working-tree diff; directory grouping; staged-only or unstaged-only scope; show ignored. Compact layout, line endings, separate index and working tree panes, unchanged and skip-worktree are absent |
| Clean Working Tree | Absent |
| Move or Rename | Present inside the repository from the changes list |
| Toggle Assume Unchanged, Toggle Skip Worktree | Absent |
| Undo Last Commit | Amend exists. A one-step undo of the last commit does not |

### Branch, rebase, and history rewriting

| SmartGit command | SannyGit |
| --- | --- |
| Add Branch, Check Out, Rename, Delete | Present. An unmerged local branch can be deleted after confirmation. The current branch and a worktree branch stay protected |
| Add Tag | Partial. Lightweight tag without message; annotated tag when a message is entered. Signed tags follow repository `tag.gpgSign`; SannyGit does not enable signing by itself |
| Merge: Create Merge-Commit, Merge to Working Tree | Present |
| Fast-Forward, Squash | Present in the main merge dialog (`merge::Mode`) and when merging a tag from the branch menu |
| Rebase HEAD to a commit | Present for a clean branch onto one selected commit |
| Rebase Interactive From, reorder, squash, edit message, edit author, split, modify commit | Absent. The rebase command disables interactive options, autostash, and update-refs |
| Continue, Skip, Abort, Step during rebase, cherry-pick, or revert | Partial. Continue, Skip, and Abort on the Changes banner for merge, cherry-pick, revert, and rebase; text conflict solver during those sequences. **Step** is absent |
| Cherry-Pick, Revert | Present from journal and history commit menus (no optional confirmation dialog) |
| Reset, Reset Advanced | Present from remote branch, tag, journal commit, and local branch menus |
| Set Tracked Branch, Stop Tracking | Present on the local branch menu (also set upstream from push) |
| Git-Flow: feature, release, hotfix, support | Present. Branch → Git-Flow provides SmartGit-style Light and Full naming configuration (including remote and version-tag prefixes), Start/Finish for `feature`, `release`, and `hotfix`, `Integrate Develop`, `Start Support Branch`, optional lightweight version tags, and Conflict Solver integration |
| Local branch context menu: Merge, Rebase, Log, Push, Reset, Copy Message, Copy ID | Present |

### Remote

| SmartGit command | SannyGit |
| --- | --- |
| Fetch, Push, Push To, Manage Remotes | Present. Push uses `--no-force` by default, with explicit reviewed `--force-with-lease` for non-fast-forward updates |
| Pull with merge | Present. Fast-forward when possible; otherwise a merge commit (uncommitted changes kept when incoming commits do not touch those files) |
| Pull with rebase | Present on the Pull dialog (requires a clean working tree) |
| Fetch All, Fetch More, Push Up To | Push Up To is present from a commit menu on the tracked branch. Fetch All and Fetch More are absent |
| Synchronize as pull-then-push and push-then-pull | Sync is push, then a fast-forward pull |
| Remote rename as a first-class command, connection properties | URLs can be edited. Renaming the remote is not a separate command |
| Push to Gerrit | Absent |

### Query, journal, and log

| SmartGit command | SannyGit |
| --- | --- |
| Log, graph, current branch and all branches | Present, with the load limits above |
| Journal: incoming, outgoing, and rewritten commits | Ahead/behind tracking exists. The journal does not color incoming, outgoing, or rewritten commits, and it has no second comparison branch |
| Blame | Menu item is disabled |
| Commit context menu: Log, Merge, Rebase, Reset, Reset Advanced, Push, Copy Message, Copy ID | Present on journal and history commits, with Cherry-Pick, Revert, Check Out, New Branch…, Compare with HEAD, and two-commit compare via comparison commit |
| Compare two commits, compare with HEAD, reveal commit | Partial. Compare with HEAD and two-commit compare (set comparison commit) are present. No **Reveal commit** command |
| File log | Present from the changes list (`open_file_log`) |
| Format Patch | Present on a tag when repository data is current |
| Filter the graph by selected refs, recyclable commits | Absent |
| Drag a ref or a commit to rebase or merge | Absent |

### Tools, conflict solver, and AI

| SmartGit command | SannyGit |
| --- | --- |
| Preferences, themes, Git executable, Git config | Present. Interface language is English only |
| Conflict Solver during a merge | Present for text conflicts, including ours, theirs, and recreate |
| Conflict Solver layouts, inner-line apply, whitespace modes, save and find | Absent |
| Continue the same solver through rebase, cherry-pick, and revert | Present for cherry-pick, revert, and rebase (`Sequencing::Rebase`), same as merge |
| External compare and merge tools | Present. Configured in Preferences → External Tools (command + placeholder arguments) and launched from Changes context menu, diff header, and Conflict Solver |
| Configurable toolbar and accelerators | Fixed toolbar. The Log toolbar button opens the current branch history (`open_current_branch_log`) and focuses the journal |
| AI commit message | Present for an OpenAI-compatible server |
| AI reword, explain commit, explain diff, stash description, Git Notes | Absent |
| Garbage collection, output log, proxy, spellcheck | Absent |

### Submodule, subtree, LFS, bisect, review

| SmartGit menu | SannyGit |
| --- | --- |
| Submodule: add, initialize, synchronize, reset, deactivate, deinit, unregister, open | `Remote → Submodule` provides separate confirmation dialogs. Initialize/Synchronize support one or all submodules and optional Pull (checkout of recorded commits). Add is a two-step remote/local repository wizard with separate local path and .gitmodules URL. Deactivate sets local active=false; Initialize reactivates. Unregister keeps the directory and stages metadata removal. Fetch/Pull of the parent do not recurse. |
| Subtree: add, merge, push, reset, split | Absent |
| LFS: install, track, lock, unlock, prune | Present. `Local → LFS` and the Changes **LFS** submenu: Install…, Track…, Lock, Unlock, Prune…, with availability-gated enablement |
| Bisect: start, good, bad, try, reset | Absent |
| Review: pull requests, merge requests, comments, CI | GitHub.com browser PR creation and read-only sync for open PR presence and latest Actions run. |
| Git Notes | History reads with `--no-notes`; no Notes UI |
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
| Index Editor | Hunk, line, inner-line, and selection | Hunk and line only | Inner-line apply and explicit selection staging if SmartGit parity is required | Phase 2 extension |
| Changes view | Compact, line endings, index vs working tree, unchanged, skip-worktree | Grouping, scope, ignored, side-by-side, ignore-whitespace | Add remaining view options or document deliberate omissions | Phase 2 extension |
| Discard | Directories, submodules, conflicts outside an active merge | Multi-file discard with per-file 2 MiB cap; still refuses directories and submodule gitlinks | Extend for submodule paths after phase 6 submodule work, or keep refusing | Phase 6 |
| Main Merge dialog | Fast-forward and squash beside create commit and merge to working tree | **Done:** Fast-Forward and Squash Merge in the main picker (`merge::Mode`) | Squash conflicts still use merge flow | Phase 3 |
| Rebase in progress | Continue, Skip, Abort, Step, conflict solver | **Partial:** Continue, Skip, Abort on the Changes banner; `Sequencing::Rebase` enables the conflict solver like merge | **Step** command; richer rebase UI | Phase 3 |
| Cherry-pick / Revert | Confirm optional; Continue and Skip; revert merge with parent choice | **Done:** Continue/Skip on banner; merge-commit revert parent dialog; **no** optional confirmation yet | Optional confirmation dialog | Phase 3 |
| Cherry-pick preflight | Same safety checks as merge | **Done:** `git::preflight_apply_commit` (including untracked collision checks when enabled) | — | Phase 3 |
| Commit menu parity | Checkout, new branch, compare with HEAD, compare two commits | **Done:** Check Out, New Branch…, Compare with HEAD, comparison commit and two-commit compare | Reveal commit if required for parity | Phase 3 |
| File history | File log from selection | **Done:** Log on a changed file opens a history window with `git rev-list --follow` | — | Phase 3 |
| Journal presentation | Incoming, outgoing, rewritten coloring; second comparison branch | Ahead/behind in status; plain graph | Color journal rows; optional comparison ref | Later UX, not in current phases |
| Remote push | Push Up To from ref and commit menus | Push Up To from commit menu on tracked branch | Broader Push Up To entry points if SmartGit exposes more | Phase 4 |
| Pull | Merge or rebase pull | **Done:** FF merge or rebase on Pull dialog; clean-tree check for rebase | — | Phase 4 |
| Force push | Explicit reviewed non-FF push | **Done:** `--no-force` by default; explicit reviewed `--force-with-lease` against the reviewed remote OID in Push, Branch Push / Push To, and Push Up To | — | Phase 4 |
| Format Patch / Pull rebase in menu | Available where SmartGit enables them | **Done:** Format Patch on tags; Pull rebase on Pull dialog | — | Phase 5 |
| Annotated tags | Create annotated and signed tags | Annotated when message is set; signing follows `tag.gpgSign` only | Signed-tag UX if SmartGit parity requires explicit -s/-u | Phase 6 |
| Submodule | Full submodule window | Commands and confirmation dialogs | Commands implemented; Discard refuses gitlinks, use Reset Gitlink | Phase 6 |
| LFS | Install, track, lock, prune | **Done:** menus and dialogs | Status surfacing in Changes if gaps remain | Phase 6 |
| Git-Flow | Feature, release, hotfix | **Done:** Branch → Git-Flow | — | Shipped (listed in phase 6) |

### Phase completion notes (vs SmartGit)

| Phase | Delivered | Still missing for SmartGit parity |
| --- | --- | --- |
| 1 | Toolbar Log → history window; tag FF merge; copy tag message | — |
| 2 | Hunk/line editor; core changes view options; multi-file discard; stash selection; move/rename | Inner-line, compact, line endings, index/working panes, skip-worktree, assume unchanged |
| 3 | Journal/branch commit menus; cherry-pick/revert with banner; merge FF/squash; compare; file log; rebase continue/skip/abort + solver | Optional cherry-pick/revert confirm; rebase **Step**; reveal commit |
| 4 | Pull merge/rebase; unmerged delete; force-with-lease; set/stop tracking; worktree checkout hint | Fetch All / Fetch More; more Push Up To entry points |
| 5 | Open in Terminal; favorites section; group reorder; external tools | — |
| 6 | LFS; Git-Flow; partial submodules; annotated tags (no forced signing) | Notes; bisect; interactive rebase; clean working tree; signed-tag workflow |
| 7 | — | Hosting APIs, Review, Standard window |

## Proposed order

Each phase should leave the current Working Tree usable. A disabled command
stays disabled until its action is real.

### 1. Commands the window already shows — **complete**

Wire or remove the disabled controls whose meaning is already clear.

- Toolbar Log opens the history window for the current branch (`open_current_branch_log`). **Implemented.**
- Repository favorite and rename of a bookmark. **Implemented** (persisted; favorites section in Repositories).
- Rename, delete, and reorder of a repository group. **Implemented** (header menus and drag-and-drop).
- Fast-Forward Merge on a tag via the merge confirmation. **Implemented.**
- Copy Message for a tag. **Implemented.**

Blame stays disabled. Review commands are available for GitHub.com. Format Patch on tags is enabled when repository data is current.

### 2. Working-tree diff and file commands — **complete for phase scope**

This is the largest daily gap with SmartGit's Working Tree for *advanced* diff UX.

- Stage, unstage, and discard a hunk and a selected line from the diff. **Implemented.**
- Side-by-side and unified modes in the working-tree diff, plus ignore-whitespace. **Implemented.**
- Changes view options: group by directory, show only staged or only unstaged, show ignored files. **Implemented.**
- Discard for several selected files, still with the review dialog. **Implemented** (per-file 2 MiB cap).
- Stash the selection, and rename a stash entry. **Implemented.**
- Move or rename a file inside the repository. **Implemented.**

Remaining SmartGit gaps: inner-line and selection staging; compact layout, line endings, separate index/working panes; skip-worktree and assume unchanged; clean working tree (phase 6).

Index Editor stays inside the existing diff panel. A separate three-pane HEAD / Index / working-tree window can wait.

### 3. Operations on commits — **mostly complete**

SmartGit starts these from the graph, the journal, and the branch menu.

- Context menu on journal commit and local branch: Log, Merge, Rebase, Reset, Reset Advanced, Push, Copy message, Copy id. **Implemented.** Log from the journal opens branch history on that commit. Push from a commit fast-forwards the tracked remote up to that commit.
- Cherry-pick and revert with merge preflight. **Implemented** (`preflight_apply_commit`); Continue/Skip/Abort on the banner; revert merge parent dialog. **Remaining:** optional confirmation dialog.
- Rebase Continue, Skip, and Abort while a rebase is in progress; conflict solver for rebase. **Implemented.** **Remaining:** **Step** command.
- Squash merge and fast-forward in the main merge dialog. **Implemented.**
- Compare the selected commit with HEAD, then compare two selected commits. **Implemented** (comparison commit).
- File history for the selected path. **Implemented** from the changes list.

Interactive rebase, reorder, and split stay in phase 6. Non-interactive rebase keeps refusing autostash and update-refs until interactive rebase has its own design.

### 4. Remote and branch safety — **complete**

- Pull option to rebase the local branch onto the fetched tip, with the same clean-tree check as Rebase. **Implemented.**
- Pull with merge when fast-forward is not possible. **Implemented.**
- Delete of a local branch that is not merged, behind an explicit confirmation. **Implemented.**
- Push of a reviewed non-fast-forward update only when the user chooses it, using `--force-with-lease`. **Implemented.**
- Set Tracked Branch and Stop Tracking from the local branch. **Implemented.**
- Mark a local branch checked out in another worktree and offer to open that worktree. **Implemented.**

### 5. Repository list and local tools — **complete**

- Open in Terminal. **Implemented.**
- Favorites section and persisted rename of a bookmark. **Implemented.**
- Group rename, delete, and reorder. **Implemented.**
- Optional external diff and merge tool in Preferences. **Implemented.**

### 6. Repository types SmartGit treats as normal Git — **in progress**

These are separate backends, each with its own tests.

- Submodule add, init, update, deinit, synchronize, unregister, open, and reset of the gitlink. Discard refuses gitlinks; use Reset Gitlink to restore the recorded commit without overwriting local files.
- Git LFS install, track, lock, unlock, prune. **Implemented.**
- Git Notes on a commit. **Not started** (history uses `--no-notes`).
- Bisect start, good, bad, and reset. **Not started.**
- Annotated tags without enabling `tag.gpgSign` by surprise. **Partial** (message → annotated; empty → lightweight).
- Interactive rebase from a selected commit. **Not started.**
- Git-Flow feature, release, and hotfix sequence. **Implemented** (shipped ahead of strict phase ordering).
- Clean of untracked files, with a review list. **Not started.**

### 7. Hosting and the Standard window — **started**

Review detects GitHub.com from the repository remote, opens the branch comparison in the browser, and queries GitHub for open PR presence and the latest Actions run for the checked-out branch. Configure shows the detected URL and manages an optional per-repository token in the system credential store. Other providers, integrated PR lists and comments, merge actions, and the Standard window remain open.

AI explain, reword, and stash descriptions belong with that decision as well. Commit-message generation already exists and should stay on the configured OpenAI-compatible server.

## Not a SannyGit goal

These ship in this SmartGit build and do not belong on the Working Tree roadmap:

- DeepGit blame and origin perspectives
- License registration, on-premise license server, and update server
- Jira commit templates and Gerrit push
- Custom toolbar designer, heap dumps, and the debug menu
- Spellcheck dictionaries and a built-in text editor
- Company-wide installation and a private updater

## Limits that remain until their phase

- History search covers loaded commits only, with a 10,000 commit cap.
- Discard reviews at most 2 MiB per file; directories and submodule gitlinks are refused outside an active merge.
- Cherry-pick, revert, and rebase can be aborted, continued, or skipped from the Changes banner; the text conflict solver applies during merge, cherry-pick, revert, and `Sequencing::Rebase`. There is no rebase **Step** command.
- Ordinary push uses `--no-force`; rewriting remote history requires an explicit reviewed `--force-with-lease` push.
- Tags without a message are always lightweight; annotated tags require a message. Signing follows repository `tag.gpgSign` only.
- The interface language is English.