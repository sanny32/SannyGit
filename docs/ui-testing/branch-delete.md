# Delete…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.delete`
- **Scenario file:** `branch-delete.md`
- **Product status:** implemented

## When the item is enabled

Branch can be deleted (merged or confirmed unmerged).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- Playground branch `old/merged-sidebar`.

## Tester actions

1. Open the **Branch** menu and choose **Delete…**.
2. Confirm deletion.

## Expected result

- Branch disappears from the list.

## Additional / negative checks

- Current and worktree branches are protected.
