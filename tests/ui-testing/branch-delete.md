# Delete…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.delete`
- **Scenario file:** `branch-delete.md`
- **Product status:** implemented

## When the item is enabled

A deletable local branch (not checked out and not attached to another worktree), remote branch, or tag is selected in Branches.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground contains merged branch `old/merged-sidebar` and tags `v0.9.0`, `v1.0.0`.

## Tester actions

1. Select `old/merged-sidebar` (or an unmerged local branch, remote branch, or tag) in Branches.
2. Open the **Branch** menu and choose **Delete…**.
3. Confirm deletion in the dialog (unmerged local branches require explicit confirmation).

## Expected result

- The deleted branch or tag disappears from the Branches tree and Git refs.

## Additional / negative checks

- The checked-out branch (`main`) and worktree branch (`feature/widget`) keep **Delete…** disabled.
