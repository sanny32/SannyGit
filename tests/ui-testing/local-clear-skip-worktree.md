# Clear Skip Worktree

## Metadata

- **Menu:** Local → Skip Worktree
- **Action ID:** `local.clear_skip_worktree`
- **Scenario file:** `local-clear-skip-worktree.md`
- **Product status:** implemented

## When the item is enabled

One or more tracked files are selected in the Changes list and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- A file is flagged `skip-worktree` and visible via **View → Show 'Skip Worktree' Files**.

## Tester actions

1. Select the `skip-worktree` file in the Changes list.
2. Open **Local → Skip Worktree → Clear Skip Worktree**.

## Expected result

- Git clears the `skip-worktree` bit (`git update-index --no-skip-worktree`) and normal change tracking resumes.
