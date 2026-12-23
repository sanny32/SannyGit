# Show Changes

## Metadata

- **Menu:** Query
- **Action ID:** `query.show_changes`
- **Scenario file:** `query-show-changes.md`
- **Default shortcut:** F4
- **Product status:** implemented

## When the item is enabled

Not blocked by reads and either a file is selected in Changes or a commit is selected in Journal/History.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a file in Changes and run **Query → Show Changes** (or press **F4**) to load/focus its diff.
2. Alternatively, clear file selection, select a commit in Journal, and press **F4**.

## Expected result

- For a selected file, its diff loads in the Diff panel; for a selected commit, the History/commit-details view opens for that commit.
