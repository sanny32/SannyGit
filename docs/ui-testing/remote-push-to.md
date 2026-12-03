# Push To…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.push_to`
- **Scenario file:** `remote-push-to.md`
- **Default shortcut:** Alt+Shift+PageUp (Cmd+Shift+PageUp on macOS)
- **Product status:** implemented

## When the item is enabled

Open repository with current refs and either a selected branch/tag in Branches or a checked-out local branch.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a local branch, remote branch, or tag (e.g. `v1.0.0`) in Branches.
2. Open **Remote → Push To…**.
3. Choose target remote/destination (or review tag target) and confirm push.

## Expected result

- Selected ref is pushed to the chosen destination on the remote (`git ls-remote origin` reflects the pushed ref).
