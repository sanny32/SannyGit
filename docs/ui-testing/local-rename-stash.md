# Rename Stash…

## Metadata

- **Menu:** Local
- **Action ID:** `local.rename_stash`
- **Scenario file:** `local-rename-stash.md`
- **Default shortcut:** F2 (when a stash is selected)
- **Product status:** implemented

## When the item is enabled

A stash entry is selected under **Stashes** in the Branches panel and stash operations are allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Expand **Stashes** in Branches and select `wip: experimental logging`.

## Tester actions

1. Select a stash entry in the Branches panel.
2. Open **Local → Rename Stash…**.
3. Edit the stash description and confirm rename.

## Expected result

- The stash message updates in the Branches panel and matches `git stash list`.

## Additional / negative checks

- With no stash entry selected, **Rename Stash…** is disabled.
