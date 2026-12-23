# Show Unversioned Files

## Metadata

- **Menu:** View
- **Action ID:** `view.show_unversioned`
- **Scenario file:** `view-show-unversioned.md`
- **Default shortcut:** Ctrl+2 (Cmd+2 on macOS)
- **Product status:** implemented

## When the item is enabled

Not busy and either a repository is selected or Changes is non-empty (checkable toggle).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has untracked `scratch/local.txt`.

## Tester actions

1. Toggle **View → Show Unversioned Files** off and back on.

## Expected result

- `scratch/local.txt` disappears when unchecked and reappears when checked.
