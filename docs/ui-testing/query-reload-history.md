# Reload History

## Metadata

- **Menu:** Query
- **Action ID:** `query.reload_history`
- **Scenario file:** `query-reload-history.md`
- **Default shortcut:** Ctrl+Shift+F5
- **Product status:** implemented

## When the item is enabled

History reload is allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- History view has a loaded page of commits.

## Tester actions

1. Open the **Query** menu and choose **Reload History**.

## Expected result

- History reloads; selection/scroll behave as described in the UI.
