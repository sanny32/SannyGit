# Stashes…

## Metadata

- **Menu:** Local
- **Action ID:** `local.stashes`
- **Scenario file:** `local-stashes.md`
- **Default shortcut:** Ctrl+S
- **Product status:** implemented

## When the item is enabled

Stash operations are allowed for the repository.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- Playground has one stash entry.

## Tester actions

1. Open the **Local** menu and choose **Stashes…**.
2. Apply, drop, or create a stash from the current selection.

## Expected result

- Stash list matches `git stash list`.
