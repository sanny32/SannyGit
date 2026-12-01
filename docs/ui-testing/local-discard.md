# Discard…

## Metadata

- **Menu:** Local
- **Action ID:** `local.discard`
- **Scenario file:** `local-discard.md`
- **Product status:** implemented

## When the item is enabled

Discardable changes are selected.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Select an unstaged file.
2. Open the **Local** menu and choose **Discard…**.
3. Confirm discard in the dialog.

## Expected result

- File changes revert to HEAD.

## Additional / negative checks

- Cancel in the dialog keeps changes.
