# Select Repository Root

## Metadata

- **Menu:** Edit
- **Action ID:** `edit.select_repository_root`
- **Scenario file:** `edit-select-repository-root.md`
- **Product status:** implemented

## When the item is enabled

At least one visible file exists in the Changes list.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Edit** menu and choose **Select Repository Root**.

## Expected result

- All visible files in the Changes list across the repository are selected.

## Additional / negative checks

- When no visible changes exist, the item is disabled.
