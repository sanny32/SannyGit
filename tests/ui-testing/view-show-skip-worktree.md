# Show 'Skip Worktree' Files

## Metadata

- **Menu:** View
- **Action ID:** `view.show_skip_worktree`
- **Scenario file:** `view-show-skip-worktree.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Mark a tracked file with `Local → Skip Worktree → Set Skip Worktree` (or `git update-index --skip-worktree <path>`).

## Tester actions

1. Open the **View** menu and toggle **Show 'Skip Worktree' Files** on.
2. Inspect the Files list for the marked file.

## Expected result

- Files flagged `skip-worktree` in the index are displayed in the Files list.
- Toggling off hides them again.
