# Properties…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.properties`
- **Scenario file:** `remote-properties.md`
- **Product status:** implemented

## When the item is enabled

Open repository with remote operations allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Remote → Properties…**.
2. Review configured remotes in the table view (`Name`, `Fetch URL`, `Push URL`).
3. Select a remote and test **Edit URLs…**, **New Remote**, or **Remove Remote**.

## Expected result

- Table entries and saved fetch/push URLs match `git remote -v`.

## Additional / negative checks

- Cancel in any sub-form discards edits without changing `.git/config`.
