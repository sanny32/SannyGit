# Manage Remotes…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.manage`
- **Scenario file:** `remote-manage.md`
- **Product status:** implemented

## When the item is enabled

Open repository.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Remote** menu and choose **Manage Remotes…**.
2. Add, rename, or remove a remote (do not delete test `origin` without a backup).

## Expected result

- The dialog list matches `git remote -v` after save.
