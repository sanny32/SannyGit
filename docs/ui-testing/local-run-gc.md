# Run Garbage Collector…

## Metadata

- **Menu:** Local
- **Action ID:** `local.run_gc`
- **Scenario file:** `local-run-gc.md`
- **Product status:** implemented

## When the item is enabled

The menu item is enabled when the open repository's view is current and the app is idle.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. In a disposable repository, create a stash and note the current branch and worktree changes.
2. Select **Local → Run Garbage Collector…**. Verify that all three options start unchecked.
3. Toggle an option and cancel. Reopen the dialog and confirm that all options are unchecked.
4. Run garbage collection with the default options. Check the status bar and inspect the stash and worktree afterward.
5. Reopen the dialog and enable aggressive optimization, immediate pruning, and reflog expiry. Close other tools that may write to the test repository, then run garbage collection.

## Expected result

- Cancel closes the dialog without starting a job.
- Run closes the dialog immediately. The status bar reports progress and completion. A Git error appears in a modal dialog.
- Default garbage collection follows the repository's Git retention settings and preserves the newly created stash under standard settings.
- Reflog expiry clears the reflogs and deletes all stashes. The current branch tip and worktree changes remain intact.
