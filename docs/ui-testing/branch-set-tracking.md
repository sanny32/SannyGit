# Set Tracked Branch…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.set_tracking`
- **Scenario file:** `branch-set-tracking.md`
- **Product status:** implemented

## When the item is enabled

A local branch is selected in Branches and at least one remote-tracking branch exists.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a local branch in Branches.
2. Open **Branch → Set Tracked Branch…**.
3. Choose a remote-tracking branch as upstream and confirm.

## Expected result

- Upstream tracking updates in Branches and matches `git branch -vv`.

## Additional / negative checks

- Selecting a remote branch or tag disables **Set Tracked Branch…**.
