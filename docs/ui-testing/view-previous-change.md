# Previous Change

## Metadata

- **Menu:** View
- **Action ID:** `view.previous_change`
- **Scenario file:** `view-previous-change.md`
- **Default shortcut:** Shift+F6
- **Product status:** implemented

## When the item is enabled

At least one visible change exists before the currently selected row in Changes (or no row is selected yet).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select the second or later file in Changes.
2. Open **View → Previous Change** (or press **Shift+F6**).

## Expected result

- Selection moves up by one visible file and the Diff panel updates to that file.

## Additional / negative checks

- When the first visible file is selected, **Previous Change** is disabled.
