# Fix Line-Endings…

## Metadata

- **Menu:** Local
- **Action ID:** `local.fix_line_endings`
- **Scenario file:** `local-fix-line-endings.md`
- **Product status:** implemented

## When the item is enabled

One or more eligible tracked files are selected in the Changes list and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a modified text file (such as `docs/notes.md`) in the Changes list.
2. Open the **Local** menu and choose **Fix Line-Endings…**.
3. Choose the target line-ending conversion (LF / CRLF) and confirm or cancel.

## Expected result

- The Fix Line-Endings dialog opens for the selected file(s) and normalizes line endings when confirmed.
