# Pull…

## Metadata

- **Menu:** Remote
- **Action ID:** `remote.pull`
- **Scenario file:** `remote-pull.md`
- **Default shortcut:** Ctrl+PageDown
- **Product status:** implemented

## When the item is enabled

Remote operations allowed; no blocking conflict operation.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Remote** menu and choose **Pull…**.
2. Choose merge/rebase if offered; complete pull.

## Expected result

- The current branch advances or a conflict dialog appears.
