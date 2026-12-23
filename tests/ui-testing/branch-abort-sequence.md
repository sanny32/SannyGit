# Abort

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.abort_sequence`
- **Scenario file:** `branch-abort-sequence.md`
- **Product status:** implemented

## When the item is enabled

A merge, cherry-pick, revert, or rebase sequence is currently in progress.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Merge `conflict/demo` into `main` so a merge conflict sequence is active.

## Tester actions

1. Open **Branch → Abort**.
2. Confirm abort in the dialog.

## Expected result

- The in-progress operation aborts and the repository returns to its pre-operation state.

## Additional / negative checks

- When no merge/rebase/cherry-pick/revert is in progress, **Abort** is disabled.
