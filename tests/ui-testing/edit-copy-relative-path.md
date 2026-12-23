# Copy Relative Path

## Metadata

- **Menu:** Edit
- **Action ID:** `edit.copy_relative_path`
- **Scenario file:** `edit-copy-relative-path.md`
- **Default shortcut:** Alt+Shift+Insert (Shift+Cmd+C on macOS)
- **Product status:** implemented

## When the item is enabled

One or more files are selected in Changes.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select `docs/notes.md` in Changes.
2. Open **Edit → Copy Relative Path** and paste into a text field.

## Expected result

- Clipboard contains repository-relative path(s), e.g. `docs/notes.md`.
