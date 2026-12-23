# Delete…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.delete`
- **Scenario file:** `remote-delete.md`
- **Product status:** implemented

## When the item is enabled

Open repository with remote operations allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Add a disposable test remote first (do not delete playground `origin` without a backup).

## Tester actions

1. Open **Remote → Delete…**.
2. Select the disposable remote row in the Manage Remotes table, click **Remove Remote**, tick confirmation, and submit.

## Expected result

- The remote and its cached remote-tracking refs are removed (`git remote -v`).
