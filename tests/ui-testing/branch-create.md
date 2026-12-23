# Add Branch…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.create`
- **Scenario file:** `branch-create.md`
- **Default shortcut:** F7
- **Product status:** implemented

## When the item is enabled

Open repository with current refs loaded and an existing HEAD commit.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Branch** menu and choose **Add Branch…** (or press **F7**).
2. Name the branch `test/ui-manual` and confirm (with or without checkout).

## Expected result

- Branch `test/ui-manual` appears in the Branches panel and matches `git branch`.
