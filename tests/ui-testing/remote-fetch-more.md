# Fetch More…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.fetch_more`
- **Scenario file:** `remote-fetch-more.md`
- **Product status:** implemented

## When the item is enabled

An open repository with a configured remote is selected and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Remote** menu and choose **Fetch More…**.
2. Configure the fetch options (remote / depth / tags) and confirm.

## Expected result

- The Fetch More dialog opens and fetches additional history/refs from the chosen remote without errors.
