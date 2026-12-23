# Check Out…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.check_out`
- **Scenario file:** `branch-check-out.md`
- **Default shortcut:** Ctrl+G (Cmd+G on macOS)
- **Product status:** implemented

## When the item is enabled

A switchable branch/tag is selected in Branches or a commit is selected in Journal/History.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has branches `develop`, `hotfix/security`, and worktree branch `feature/widget`.

## Tester actions

1. Select `develop` (or a remote branch, tag, or journal commit).
2. Open **Branch → Check Out…** (or press **Ctrl+G** / **Cmd+G**).
3. Complete checkout (confirm detached HEAD for a tag/commit, or worktree dialog for `feature/widget`).

## Expected result

- HEAD switches to the chosen ref/commit; status bar and Branches panel update to match `git branch`.

## Additional / negative checks

- Selecting the already checked-out branch disables **Check Out…**.
- Selecting a branch checked out in another worktree offers to open that worktree instead of failing silently.
