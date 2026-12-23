# Copy Message

## Metadata

- **Menu:** Edit
- **Action ID:** `edit.copy_message`
- **Scenario file:** `edit-copy-message.md`
- **Product status:** implemented

## When the item is enabled

A commit is selected in Journal or the History window.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a commit row in Journal (or in the History window).
2. Open **Edit → Copy Message** and paste into a text editor.

## Expected result

- Clipboard contains the selected commit's message.

## Additional / negative checks

- With no commit selected, **Copy Message** is disabled.
