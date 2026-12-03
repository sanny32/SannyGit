# Copy ID

## Metadata

- **Menu:** Edit
- **Action ID:** `edit.copy_id`
- **Scenario file:** `edit-copy-id.md`
- **Product status:** implemented

## When the item is enabled

A commit with a non-empty hash is selected in Journal or the History window.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a commit row in Journal (or in the History window).
2. Open **Edit → Copy ID** and paste into a text editor.

## Expected result

- Clipboard contains the commit hash matching `git rev-parse`.

## Additional / negative checks

- With no commit selected, **Copy ID** is disabled.
