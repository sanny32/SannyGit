# Set Skip Worktree

## Metadata

- **Menu:** Local → Skip Worktree
- **Action ID:** `local.set_skip_worktree`
- **Scenario file:** `local-set-skip-worktree.md`
- **Product status:** implemented

## When the item is enabled

One or more tracked files are selected in the Changes list and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a tracked file (such as `docs/notes.md`) in the Changes list.
2. Open **Local → Skip Worktree → Set Skip Worktree**.
3. Enable **View → Show 'Skip Worktree' Files** to verify.

## Expected result

- Git sets the `skip-worktree` bit on the selected file (`git ls-files -v` shows `S`).
