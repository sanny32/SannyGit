# Fetch

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.fetch`
- **Scenario file:** `remote-fetch.md`
- **Default shortcut:** Alt+Shift+PageDown (Cmd+Shift+PageDown on macOS)
- **Product status:** implemented

## When the item is enabled

Open repository with remote operations allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- New commits exist on `origin` (pushed from another clone).

## Tester actions

1. Open the **Remote** menu and choose **Fetch**.
2. Confirm fetch for the target remote.

## Expected result

- Remote-tracking branches and tags update without merging into the current branch.
