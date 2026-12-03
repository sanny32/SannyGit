# Pull…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.pull`
- **Scenario file:** `remote-pull.md`
- **Default shortcut:** Alt+PageDown (Cmd+PageDown on macOS)
- **Product status:** implemented

## When the item is enabled

Open repository with remote operations allowed and no blocking operation active.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Remote** menu and choose **Pull…**.
2. Choose fast-forward / merge or rebase mode (rebase requires a clean working tree) and confirm pull.

## Expected result

- The current branch advances cleanly, or a conflict banner/Conflict Solver prompt appears when incoming commits conflict.
