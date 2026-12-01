# Rebase…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.rebase_picker`
- **Scenario file:** `branch-rebase-picker.md`
- **Product status:** implemented

## When the item is enabled

Same availability as merge for history operations.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Branch** menu and choose **Rebase…**.
2. Choose upstream; start rebase.

## Expected result

- History rewinds or continue dialog appears on conflict.
