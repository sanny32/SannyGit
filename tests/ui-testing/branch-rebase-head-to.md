# Rebase HEAD To…

## Metadata

- **Menu:** Branch → Rebase
- **Action ID:** `branch.rebase_head_to`
- **Scenario file:** `branch-rebase-head-to.md`
- **Default shortcut:** Ctrl+D (Cmd+D on macOS)
- **Product status:** implemented

## When the item is enabled

Open repository with commits and rebase/merge operations allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Check out `experiment/diverged` with a clean working tree.

## Tester actions

1. Open **Branch → Rebase → Rebase HEAD To…** (or press **Ctrl+D** / **Cmd+D**).
2. Choose target commit/branch (e.g. `main`) and confirm.

## Expected result

- Commits replay onto the target commit, or rebase pauses on conflicts with Continue/Skip/Abort and Conflict Solver.

## Additional / negative checks

- Dirty working tree blocks non-interactive rebase with a clear message.
