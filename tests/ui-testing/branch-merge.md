# Merge…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.merge`
- **Scenario file:** `branch-merge.md`
- **Default shortcut:** Ctrl+M (Cmd+M on macOS)
- **Product status:** implemented

## When the item is enabled

Open repository with commits and merge operations allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has `hotfix/security` (fast-forward) and `conflict/demo` (conflict).

## Tester actions

1. Open **Branch → Merge…** (or press **Ctrl+M** / **Cmd+M**).
2. Pick a branch or commit and choose merge mode (Merge commit, Fast-Forward, Squash, or Merge to Working Tree).
3. Confirm merge.

## Expected result

- Clean merges update HEAD/working tree; conflicting merges display the Changes conflict banner and Conflict Solver option.
