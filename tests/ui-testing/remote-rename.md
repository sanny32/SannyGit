# Rename…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.rename`
- **Scenario file:** `remote-rename.md`
- **Product status:** implemented

## When the item is enabled

An open repository with at least one remote is selected and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Remote** menu and choose **Rename…**.
2. Select `origin`, enter a new name (e.g. `upstream-test`), and confirm.
3. Verify in **Remote → Properties…** or `git remote -v` (then rename back if continuing tests).

## Expected result

- The remote is renamed in Git config and remote-tracking refs update accordingly.
