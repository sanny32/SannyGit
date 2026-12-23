# Copy Path

## Metadata

- **Menu:** Edit
- **Action ID:** `edit.copy_path`
- **Scenario file:** `edit-copy-path.md`
- **Default shortcut:** Alt+Insert (Ctrl+Cmd+C on macOS)
- **Product status:** implemented

## When the item is enabled

An open repository is active and one or more files are selected in Changes.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select `docs/notes.md` in Changes.
2. Open **Edit → Copy Path** and paste into a text field.

## Expected result

- Clipboard contains the full absolute filesystem path(s) to the selected file(s).
