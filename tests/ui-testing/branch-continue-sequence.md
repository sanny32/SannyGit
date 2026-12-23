# Continue

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.continue_sequence`
- **Scenario file:** `branch-continue-sequence.md`
- **Product status:** implemented

## When the item is enabled

A cherry-pick, revert, or rebase sequence is in progress and all conflicts are resolved.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Start a conflicting cherry-pick, revert, or rebase and resolve/stage all conflicted files.

## Tester actions

1. After resolving and staging all conflicts, open **Branch → Continue**.

## Expected result

- The active Git sequence resumes and advances to the next commit or finishes cleanly.

## Additional / negative checks

- Outside an active sequence (or while unresolved conflicts remain), **Continue** is disabled.
