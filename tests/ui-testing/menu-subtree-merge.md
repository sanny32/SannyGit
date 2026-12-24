# Merge…

## Metadata

- **Menu:** Remote → Subtree
- **Action ID:** `menu.subtree_merge`
- **Scenario file:** `menu-subtree-merge.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected and either subtrees exist or a non-current branch is selected.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- Prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/subtree-demo`.

## Tester actions

1. Open **Remote → Subtree → Merge…**.
2. Choose Directory `libs/shared`, Repository `shared-lib`, Commit / Ref `main`, and confirm.

## Expected result

- Upstream changes from `shared-lib` (`v2.0.0`) are merged into `libs/shared`.

## Additional / negative checks

- On a repository without subtrees (such as `working` with `main` selected), **Merge…** is disabled.
