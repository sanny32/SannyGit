# Blame… (not implemented)

## Metadata

- **Menu:** Query
- **Action ID:** `menu.blame`
- **Scenario file:** `menu-blame.md`
- **Product status:** stub (disabled menu item)

## When the item is enabled

Menu item is visible but not implemented — always disabled.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Query** menu and choose **Blame…**.

## Expected result

- Item is disabled; tooltip shows “Not implemented yet” (or localized equivalent).
