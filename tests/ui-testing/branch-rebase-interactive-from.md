# Rebase Interactive From…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.rebase_interactive_from`
- **Scenario file:** `branch-rebase-interactive-from.md`
- **Product status:** implemented

## When the item is enabled

A rewritable commit is selected in Journal/History.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a commit earlier than HEAD in Journal.
2. Open **Branch → Rebase Interactive From…**.
3. Inspect the interactive rebase editor (pick/reword/edit/squash/drop/reorder) and confirm or cancel.

## Expected result

- The Interactive Rebase dialog opens listing commits from the selected base to HEAD.

## Additional / negative checks

- Disabled when no commit is selected.
