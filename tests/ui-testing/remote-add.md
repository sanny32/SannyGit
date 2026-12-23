# Add…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.add`
- **Scenario file:** `remote-add.md`
- **Product status:** implemented

## When the item is enabled

Open repository with remote operations allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Remote → Add…**.
2. In the Manage Remotes dialog, click **New Remote**, enter a name and fetch URL (plus optional push URL), and click **Add Remote**.

## Expected result

- The new remote appears in the remotes table and matches `git remote -v`.

## Additional / negative checks

- Invalid remote names or malformed URLs keep **Add Remote** disabled with a validation tooltip.
