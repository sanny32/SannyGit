# Reset…

## Metadata

- **Menu:** Remote → Subtree
- **Action ID:** `menu.subtree_reset`
- **Scenario file:** `menu-subtree-reset.md`
- **Product status:** implemented

## When the item is enabled

An open repository with at least one detected subtree is selected.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- Prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/subtree-demo`.

## Tester actions

1. Open **Remote → Subtree → Reset…**.
2. Choose Directory `libs/shared`, Repository `shared-lib`, Commit / Ref `shared-v1`, and confirm.

## Expected result

- The `libs/shared` subtree is reset to the selected commit/ref.

## Additional / negative checks

- On a repository without subtrees, **Reset…** is disabled.
