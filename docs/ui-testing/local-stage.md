# Stage

## Metadata

- **Menu:** Local
- **Action ID:** `local.stage`
- **Scenario file:** `local-stage.md`
- **Default shortcut:** Ctrl+T
- **Product status:** implemented

## When the item is enabled

Stagable changes are selected.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- Playground has unstaged `docs/notes.md`.

## Tester actions

1. Select a file or hunk in the changes list.
2. Open the **Local** menu and choose **Stage**.

## Expected result

- The file becomes staged; staged count increases.

## Additional / negative checks

- With no selection, the item is disabled.
