# Show 'Assume Unchanged' Files

## Metadata

- **Menu:** View
- **Action ID:** `view.show_assume_unchanged`
- **Scenario file:** `view-show-assume-unchanged.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Mark a tracked file with `Local → Assume Unchanged → Set Assume Unchanged` (or `git update-index --assume-unchanged <path>`).

## Tester actions

1. Open the **View** menu and toggle **Show 'Assume Unchanged' Files** on.
2. Inspect the Files list for the marked file.

## Expected result

- Files flagged `assume-unchanged` in the index are displayed in the Files list with their index-flag status.
- Toggling off hides them again.
