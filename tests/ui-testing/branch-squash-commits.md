# Squash…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.squash_commits`
- **Scenario file:** `branch-squash-commits.md`
- **Product status:** implemented

## When the item is enabled

A commit with a valid parent for squashing is selected in Journal/History.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a rewritable non-root commit in Journal.
2. Open **Branch → Squash…**.
3. Review/edit the combined commit message and confirm or cancel.

## Expected result

- Opens the squash dialog and combines the selected commit(s) into a single commit when confirmed.

## Additional / negative checks

- Disabled when no commit is selected or squashing is not allowed.
