# Cherry-Pick…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.cherry_pick`
- **Scenario file:** `branch-cherry-pick.md`
- **Default shortcut:** Ctrl+Shift+M (Cmd+Shift+M on macOS)
- **Product status:** implemented

## When the item is enabled

A cherry-pickable commit is selected in Journal or the History window.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a commit from another branch in Journal or History.
2. Open **Branch → Cherry-Pick…** (or press **Ctrl+Shift+M** / **Cmd+Shift+M**).

## Expected result

- The selected commit is applied onto the current branch (or enters cherry-pick conflict sequence with Continue/Skip/Abort banner).

## Additional / negative checks

- With no eligible commit selected, **Cherry-Pick…** is disabled.
