# Files from Subdirectories

## Metadata

- **Menu:** View
- **Action ID:** `view.files_from_subdirectories`
- **Scenario file:** `view-files-from-subdirectories.md`
- **Default shortcut:** Ctrl+0 (Cmd+0 on macOS)
- **Product status:** implemented

## When the item is enabled

Not busy and either a repository is selected or Changes is non-empty (checkable toggle).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has changes inside subdirectories (`src/app.rs`, `docs/notes.md`, `scratch/local.txt`).

## Tester actions

1. Open **View → Files from Subdirectories** to toggle it off.
2. Toggle it back on.

## Expected result

- When unchecked, files inside subdirectories are hidden from Changes; when checked, they reappear and selection stays valid.
