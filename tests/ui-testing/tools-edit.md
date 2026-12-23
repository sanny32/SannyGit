# Edit

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.edit`
- **Scenario file:** `tools-edit.md`
- **Product status:** implemented

## When the item is enabled

Not busy and a non-deleted file is selected in Changes.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select `docs/notes.md` in Changes.
2. Open **Tools → Edit**.

## Expected result

- The selected file opens in the configured/system editor.

## Additional / negative checks

- With no file selected or a deleted file selected, **Edit** is disabled.
