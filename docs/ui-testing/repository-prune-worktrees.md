# Prune Obsolete Worktrees…

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.prune_worktrees`
- **Scenario file:** `repository-prune-worktrees.md`
- **Product status:** implemented

## When the item is enabled

Enabled when stale worktree metadata exists (preview available).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Repository** menu and choose **Prune Obsolete Worktrees…**.
2. Review candidates and confirm prune.

## Expected result

- Git prune runs; the worktree list in the UI updates.
