# Index Editor (not implemented)

## Metadata

- **Menu:** Local
- **Action ID:** `local.index_editor`
- **Scenario file:** `local-index-editor.md`
- **Product status:** stub (disabled menu item)

## When the item is enabled

Menu item is visible for SmartGit parity but not implemented — always disabled.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Local** menu and inspect **Index Editor**.

## Expected result

- Item is disabled; tooltip shows “Not implemented yet” (or localized equivalent).
