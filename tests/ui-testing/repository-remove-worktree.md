# Remove Worktree…

## Metadata

- **Menu:** Repository
- **Action ID:** `repository.remove_worktree`
- **Scenario file:** `repository-remove-worktree.md`
- **Product status:** implemented

## When the item is enabled

Worktree metadata is loaded and removal is allowed for the selected repo.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- Playground includes `feature-worktree`.

## Tester actions

1. Open the **Repository** menu and choose **Remove Worktree…**.
2. Pick the extra worktree in the dialog and confirm removal.

## Expected result

- The worktree is removed; delete the directory manually if needed.

## Additional / negative checks

- If removal is forbidden (current worktree), the item is disabled or shows an error.
