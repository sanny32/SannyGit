# Show Only Staged Files

## Metadata

- **Menu:** View
- **Action ID:** `view.show_only_staged`
- **Scenario file:** `view-show-only-staged.md`
- **Default shortcut:** Ctrl+6 (Cmd+6 on macOS)
- **Product status:** implemented

## When the item is enabled

Not busy and either a repository is selected or Changes is non-empty (checkable toggle).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has staged `src/app.rs` and unstaged `docs/notes.md`.

## Tester actions

1. Toggle **View → Show Only Staged Files** on (or press **Ctrl+6** / **Cmd+6**).
2. Toggle it back off.

## Expected result

- Only staged files (`src/app.rs`) are listed when checked; switching off restores all changes.
