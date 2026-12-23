# Refresh

## Metadata

- **Menu:** View
- **Action ID:** `view.refresh`
- **Scenario file:** `view-refresh.md`
- **Default shortcut:** F5
- **Product status:** implemented

## When the item is enabled

Allowed when the app can refresh the working tree.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- Modify a file on disk outside the client.

## Tester actions

1. Open the **View** menu and choose **Refresh**.
2. Or press **F5** / the toolbar sync control.

## Expected result

- Changes, branches, and status match `git status`.
