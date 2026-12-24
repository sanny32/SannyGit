# Push…

## Metadata

- **Menu:** Remote → Subtree
- **Action ID:** `menu.subtree_push`
- **Scenario file:** `menu-subtree-push.md`
- **Product status:** implemented

## When the item is enabled

An open repository with at least one detected subtree is selected.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- Prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/subtree-demo`.

## Tester actions

1. Open **Remote → Subtree → Push…**.
2. Choose Directory `libs/shared`, Repository `push-target`, Target Branch `exported`, and confirm.

## Expected result

- The split subtree commits are pushed to `push-target` on branch `exported`.

## Additional / negative checks

- On a repository without subtrees, **Push…** is disabled.
