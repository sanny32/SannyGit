# Edit Author…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.edit_commit_author`
- **Scenario file:** `branch-edit-commit-author.md`
- **Product status:** implemented

## When the item is enabled

A rewritable commit is selected in Journal/History.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a rewritable commit in Journal.
2. Open **Branch → Edit Author…**.
3. Update author name/email and confirm or cancel.

## Expected result

- The Edit Author dialog opens with the current author pre-filled; confirming rewrites the commit author.

## Additional / negative checks

- Disabled when no commit is selected or rewriting pushed commits is disallowed.
