# Unstage

## Metadata

- **Menu:** Local
- **Action ID:** `local.unstage`
- **Scenario file:** `local-unstage.md`
- **Default shortcut:** Ctrl+Shift+T
- **Product status:** implemented

## When the item is enabled

Staged changes are selected.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- Playground has staged `src/app.rs`.

## Tester actions

1. Select a staged file.
2. Open the **Local** menu and choose **Unstage**.

## Expected result

- The change moves back to unstaged.
