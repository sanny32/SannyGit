# Rebase Interactive From… (not implemented)

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.rebase_interactive_from`
- **Scenario file:** `branch-rebase-interactive-from.md`
- **Product status:** stub (disabled menu item)

## When the item is enabled

Menu item is visible for SmartGit parity but not implemented — always disabled.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Branch** menu and inspect **Rebase Interactive From…**.

## Expected result

- Item is disabled; tooltip shows “Not implemented yet” (or localized equivalent).
