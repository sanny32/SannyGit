# Next Change

## Metadata

- **Menu:** View
- **Action ID:** `view.next_change`
- **Scenario file:** `view-next-change.md`
- **Default shortcut:** F6
- **Product status:** implemented

## When the item is enabled

At least one visible change exists after the currently selected row in Changes (or no row is selected yet).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select the first file in Changes.
2. Open **View → Next Change** (or press **F6**).

## Expected result

- Selection moves down by one visible file and the Diff panel updates to that file.

## Additional / negative checks

- When the last visible file is selected, **Next Change** is disabled.
