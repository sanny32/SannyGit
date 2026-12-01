# Fetch…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.fetch`
- **Scenario file:** `remote-fetch.md`
- **Default shortcut:** Alt+Shift+PageDown
- **Product status:** implemented

## When the item is enabled

Open repository with a configured remote.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- New commits exist on `origin` (push from another clone).

## Tester actions

1. Open the **Remote** menu and choose **Fetch…**.
2. Choose remote and confirm fetch.

## Expected result

- Remote branches update without merging into the current branch.
