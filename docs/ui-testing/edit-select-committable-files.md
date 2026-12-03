# Select Committable Files

## Metadata

- **Menu:** Edit
- **Action ID:** `edit.select_committable_files`
- **Scenario file:** `edit-select-committable-files.md`
- **Default shortcut:** Ctrl+Shift+A (Option+Cmd+A on macOS)
- **Product status:** implemented

## When the item is enabled

At least one visible non-conflicted, non-ignored file exists in Changes.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Edit** menu and choose **Select Committable Files**.
2. Verify which files are highlighted in the Changes list.

## Expected result

- All visible committable files (staged, unstaged, untracked) are selected.
- Conflicted and ignored files are excluded from the selection.

## Additional / negative checks

- When only conflicted or ignored files are visible (or Changes is empty), the item is disabled.
