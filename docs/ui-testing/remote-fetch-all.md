# Fetch All

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.fetch_all`
- **Scenario file:** `remote-fetch-all.md`
- **Product status:** implemented

## When the item is enabled

Open repository with remote operations allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- New commits exist on `origin` (or multiple configured remotes).

## Tester actions

1. Open the **Remote** menu and choose **Fetch All**.
2. Wait for the background fetch to finish (or test cancelling from the status bar if long-running).

## Expected result

- All configured remotes are fetched (`git fetch --all`); remote branches and tags refresh without modifying the working tree.
