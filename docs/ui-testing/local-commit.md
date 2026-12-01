# Commit

## Metadata

- **Menu:** Local
- **Action ID:** `local.commit`
- **Scenario file:** `local-commit.md`
- **Default shortcut:** Ctrl+K
- **Product status:** implemented

## When the item is enabled

There is content to commit; no blocker (conflict, empty message if required).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.
- A staged set is ready.

## Tester actions

1. Open the **Local** menu and choose **Commit**.
2. Enter message and confirm **Commit**.

## Expected result

- A new commit appears in history; staged content is cleared.
