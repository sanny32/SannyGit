# Close

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.close`
- **Scenario file:** `repository-close.md`
- **Default shortcut:** Ctrl+F4
- **Product status:** implemented

## When the item is enabled

Always.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Repository** menu and choose **Close**.

## Expected result

- The window closes; with multiple windows, only the current one closes.
