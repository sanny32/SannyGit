# Clean Working Tree…

## Metadata

- **Menu:** Local
- **Action ID:** `local.clean_working_tree`
- **Scenario file:** `local-clean-working-tree.md`
- **Product status:** implemented

## When the item is enabled

The menu item is enabled when the open repository's view is current and the app is idle.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. In a disposable repository, create an ignored file, an ignored directory containing a file, and a non-ignored untracked file. Create both staged and unstaged edits to a tracked file.
2. Select **Local → Clean Working Tree…**. Leave both options checked and click **Clean**.
3. Check that the preview lists the ignored file and directory. Cancel and verify that they still exist.
4. Reopen the dialog, uncheck **Remove only ignored files** and **Remove untracked directories**, and click **Clean**. Confirm with **Delete Files**.
5. Create a fresh ignored file and preview it with both options checked. Create another ignored file before confirming.

## Expected result

- Preview and Cancel leave the worktree and index intact.
- Confirming step 4 removes the untracked files at the root and preserves the untracked directory and tracked edits.
- The final confirmation closes the dialog immediately. The status bar reports progress and completion. A changed cleanup list or Git error appears in a modal dialog.
