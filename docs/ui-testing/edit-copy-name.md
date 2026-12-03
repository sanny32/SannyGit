# Copy Name

## Metadata

- **Menu:** Edit
- **Action ID:** `edit.copy_name`
- **Scenario file:** `edit-copy-name.md`
- **Product status:** implemented

## When the item is enabled

One or more files are selected in Changes.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select `docs/notes.md` (or multiple files) in Changes.
2. Open **Edit → Copy Name** and paste into any text field.

## Expected result

- Clipboard contains only the file basename(s), e.g. `notes.md` (newline-separated for multi-select).

## Additional / negative checks

- With no file selected in Changes, **Copy Name** is disabled.
