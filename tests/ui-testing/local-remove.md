# Remove…

## Metadata

- **Menu:** Local
- **Action ID:** `local.remove`
- **Scenario file:** `local-remove.md`
- **Default shortcut:** Ctrl+- (Cmd+- on macOS)
- **Product status:** implemented

## When the item is enabled

One or more tracked files are selected in Changes and working-tree mutations are allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Select tracked `docs/notes.md` in Changes.

## Tester actions

1. Select one or more tracked files in Changes.
2. Open **Local → Remove…** (or press **Ctrl+-** / **Cmd+-**).
3. Review the confirmation dialog, tick confirmation, and submit.

## Expected result

- Selected tracked files are removed via Git and staged as deletions.

## Additional / negative checks

- Selecting untracked or ignored files disables **Remove…**.
