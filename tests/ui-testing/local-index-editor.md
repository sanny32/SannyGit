# Index Editor

## Metadata

- **Menu:** Local
- **Action ID:** `local.index_editor`
- **Scenario file:** `local-index-editor.md`
- **Product status:** implemented

## When the item is enabled

An eligible modified file is selected in the Changes list and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select `src/app.rs` or `docs/notes.md` in the Changes list.
2. Open the **Local** menu and choose **Index Editor**.
3. Inspect the Index vs Working Tree panes and close or save edits.

## Expected result

- The Index Editor opens showing staged (index) and working-tree content with hunk/line staging controls.
