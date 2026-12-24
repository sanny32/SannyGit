# Add…

## Metadata

- **Menu:** Remote → Subtree
- **Action ID:** `menu.subtree_add`
- **Scenario file:** `menu-subtree-add.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected, no blocking operation is running, and no non-current branch is selected.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- Prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/subtree-demo`.

## Tester actions

1. Open **Remote → Subtree → Add…**.
2. Set Directory `libs/extra`, Repository `extra-lib`, Commit / Ref `main`, and confirm.

## Expected result

- The subtree is added under `libs/extra` and recorded in Git history.
