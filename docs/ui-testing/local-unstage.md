# Unstage

## Metadata

- **Menu:** Local
- **Action ID:** `local.unstage`
- **Scenario file:** `local-unstage.md`
- **Default shortcut:** Ctrl+Shift+T (Cmd+Shift+T on macOS)
- **Product status:** implemented

## When the item is enabled

One or more staged files are selected in Changes.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has staged `src/app.rs`.

## Tester actions

1. Select a staged file in the Changes list.
2. Open the **Local** menu and choose **Unstage** (or press **Ctrl+Shift+T** / **Cmd+Shift+T**).

## Expected result

- The change moves back to unstaged while preserving working-tree edits.

## Additional / negative checks

- With no staged files selected, **Unstage** is disabled.
