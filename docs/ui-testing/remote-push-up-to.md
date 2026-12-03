# Push Up To…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.push_up_to`
- **Scenario file:** `remote-push-up-to.md`
- **Product status:** implemented

## When the item is enabled

A commit ahead of the tracked remote branch is selected in Journal/History and remote push is allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Create two local commits on a tracked branch and select the first (older) unpushed commit in Journal.

## Tester actions

1. Select the target commit in Journal.
2. Open **Remote → Push Up To…**.
3. Review the commit OID and destination in the dialog and confirm.

## Expected result

- Remote branch advances only up to the selected commit, leaving newer local commits unpushed.

## Additional / negative checks

- Selecting an already-pushed commit or a branch without a tracked remote disables **Push Up To…**.
