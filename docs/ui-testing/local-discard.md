# Discard…

## Metadata

- **Menu:** Local
- **Action ID:** `local.discard`
- **Scenario file:** `local-discard.md`
- **Default shortcut:** Ctrl+Z (Windows/Linux; omitted from macOS AppKit menu to preserve text Undo)
- **Product status:** implemented

## When the item is enabled

One or more discardable files (unstaged changes, untracked/ignored files, or merge-restorable files) are selected after refresh.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has unstaged `docs/notes.md`.

## Tester actions

1. Select one or more unstaged files in Changes.
2. Open the **Local** menu and choose **Discard…**.
3. Review the file summary in the confirmation dialog, check confirmation, and confirm discard.

## Expected result

- Modified files revert to the index (or HEAD during merge); untracked files are deleted.

## Additional / negative checks

- Canceling the dialog keeps all changes intact.
- Files with staged-only changes require Unstage first; submodule gitlinks and files over 2 MiB are refused.
