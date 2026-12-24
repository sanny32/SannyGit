# Standard Window

## Metadata

- **Menu:** Window
- **Action ID:** `window.standard_window`
- **Scenario file:** `window-standard-window.md`
- **Product status:** implemented

## When the item is enabled

An open repository is available.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Window** menu and choose **Standard Window**.

## Expected result

- Opens or focuses the Standard Window layout for the active repository.
