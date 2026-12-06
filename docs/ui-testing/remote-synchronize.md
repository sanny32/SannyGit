# Synchronize…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.synchronize`
- **Scenario file:** `remote-synchronize.md`
- **Default shortcut:** Ctrl+Y (Cmd+Y on macOS)
- **Product status:** implemented

## When the item is enabled

Open repository with remote operations allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Remote** menu and choose **Synchronize…** (or press **Ctrl+Y** / **Cmd+Y**).
2. Confirm the sync dialog.

## Expected result

- SannyGit attempts to push local commits first and fast-forwards if the remote branch is ahead.
- If local and remote commits have diverged, SannyGit merges them and pushes the merge commit. If the merge stops on conflicts, resolve them, complete the merge, and run Sync again.
- Branch tracking counts update after Sync.
