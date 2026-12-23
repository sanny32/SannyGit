# Log

## Metadata

- **Menu:** Query
- **Action ID:** `query.log`
- **Scenario file:** `query-log.md`
- **Default shortcut:** Ctrl+L (Cmd+L on macOS)
- **Product status:** implemented

## When the item is enabled

Repository refresh is allowed (an open repository is selected and not busy).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. With a file selected in Changes, open **Query → Log** (or press **Ctrl+L** / **Cmd+L**): verify file history opens (`--follow`).
2. With no file selected and a branch/tag selected in Branches, open **Query → Log**: verify ref history opens.
3. With only a commit or repository active, open **Query → Log**: verify commit/current-branch history opens and focuses.

## Expected result

- History opens contextually for the active file, ref, commit, or current branch.
