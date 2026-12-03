# Fast-Forward Merge

## Metadata

- **Menu:** Branch / Tools
- **Action ID:** `branch.fast_forward / tools.fast_forward_merge`
- **Scenario file:** `branch-fast-forward.md`
- **Product status:** implemented

## When the item is enabled

A non-current local branch is selected in Branches and merge operations are allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has `hotfix/security` ahead of `main` by 1 commit.

## Tester actions

1. On `main`, select `hotfix/security` in Branches.
2. Open **Branch → Fast-Forward Merge** (or **Tools → Fast-Forward Merge**) and confirm.

## Expected result

- Current branch fast-forwards to `hotfix/security` without creating a merge commit.

## Additional / negative checks

- Selecting the current branch, a remote branch, or a tag disables **Fast-Forward Merge**.
