# Add Worktree…

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.add_worktree`
- **Scenario file:** `repository-add-worktree.md`
- **Product status:** implemented

## When the item is enabled

Requires an open repository; not busy.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- `working` is open; branch `feature/widget` exists.

## Tester actions

1. Open the **Repository** menu and choose **Add Worktree…**.
2. Set path and branch; confirm creation.

## Expected result

- The new worktree appears in the worktree list.
- `git worktree list` in a terminal matches the UI.
