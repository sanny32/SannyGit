# Set Depth…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.set_depth`
- **Scenario file:** `remote-set-depth.md`
- **Product status:** implemented

## When the item is enabled

An open repository with a configured remote is selected and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Remote** menu and choose **Set Depth…**.
2. Inspect the depth/unshallow controls and confirm or cancel.

## Expected result

- The Set Depth dialog opens and allows adjusting shallow clone depth or unshallowing against the remote.
