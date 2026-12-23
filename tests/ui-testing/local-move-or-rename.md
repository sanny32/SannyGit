# Move or Rename…

## Metadata

- **Menu:** Local
- **Action ID:** `local.move_or_rename`
- **Scenario file:** `local-move-or-rename.md`
- **Default shortcut:** F2
- **Product status:** implemented

## When the item is enabled

A single renameable file is selected in Changes and working-tree mutations are allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Select `docs/notes.md` or `scratch/local.txt` in Changes.

## Tester actions

1. Select one file in Changes.
2. Open **Local → Move or Rename…** (or press **F2**).
3. Enter a new relative path inside the repository and confirm.

## Expected result

- File moves/renames on disk (and via `git mv` for tracked files); Changes refreshes with the new path.

## Additional / negative checks

- Paths outside the repository or colliding with an existing file are rejected.
