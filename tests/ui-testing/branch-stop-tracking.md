# Stop Tracking…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.stop_tracking`
- **Scenario file:** `branch-stop-tracking.md`
- **Product status:** implemented

## When the item is enabled

A local branch that currently has an upstream configured is selected in Branches.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a tracked local branch (such as `main`) in Branches.
2. Open **Branch → Stop Tracking…** and confirm.

## Expected result

- Upstream tracking is unset (`git branch -vv` no longer shows an upstream for that branch).

## Additional / negative checks

- Selecting a local branch with no upstream disables **Stop Tracking…**.
