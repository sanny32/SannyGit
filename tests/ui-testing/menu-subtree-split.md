# Split…

## Metadata

- **Menu:** Remote → Subtree
- **Action ID:** `menu.subtree_split`
- **Scenario file:** `menu-subtree-split.md`
- **Product status:** implemented

## When the item is enabled

An open repository with at least one detected subtree is selected.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- Prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/subtree-demo`.

## Tester actions

1. Open **Remote → Subtree → Split…**.
2. Choose Directory `libs/shared`, Branch `shared-split`, and confirm.

## Expected result

- A split branch `shared-split` containing the `libs/shared` history is created.

## Additional / negative checks

- On a repository without subtrees, **Split…** is disabled.
