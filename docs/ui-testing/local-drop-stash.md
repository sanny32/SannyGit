# Drop Stash…

## Metadata

- **Menu:** Local
- **Action ID:** `local.drop_stash`
- **Scenario file:** `local-drop-stash.md`
- **Product status:** implemented

## When the item is enabled

A stash entry is selected under **Stashes** in the Branches panel and stash operations are allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Expand **Stashes** in Branches and select a stash entry.

## Tester actions

1. Select a stash entry in the Branches panel.
2. Open **Local → Drop Stash…**.
3. Confirm dropping the stash in the dialog.

## Expected result

- The entry is removed from the **Stashes** section and `git stash list`.

## Additional / negative checks

- With no stash entry selected, **Drop Stash…** is disabled.
