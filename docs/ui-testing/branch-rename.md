# Rename…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.rename`
- **Scenario file:** `branch-rename.md`
- **Default shortcut:** F2
- **Product status:** implemented

## When the item is enabled

A renamable local branch is selected.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a branch in the tree.
2. Open the **Branch** menu and choose **Rename…**.
3. Enter the new name.

## Expected result

- Branch name updates in UI and in Git.
