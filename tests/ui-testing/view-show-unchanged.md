# Show Unchanged Files

## Metadata

- **Menu:** View
- **Action ID:** `view.show_unchanged`
- **Scenario file:** `view-show-unchanged.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **View** menu and toggle **Show Unchanged Files** on.
2. Inspect the Files list.
3. Toggle **Show Unchanged Files** off again.

## Expected result

- Tracked unchanged files from the repository appear in the Files list when enabled.
- Toggling off hides unchanged files and returns to the normal changed-files list.
