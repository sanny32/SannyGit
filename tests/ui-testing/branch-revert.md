# Revert…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.revert`
- **Scenario file:** `branch-revert.md`
- **Default shortcut:** Ctrl+Alt+M (Cmd+Option+M on macOS)
- **Product status:** implemented

## When the item is enabled

A revertible commit is selected in Journal or the History window.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a commit in Journal or History.
2. Open **Branch → Revert…** (or press **Ctrl+Alt+M** / **Cmd+Option+M**).
3. If reverting a merge commit, choose the mainline parent in the dialog.

## Expected result

- A revert commit is created (or conflict sequence begins with Continue/Skip/Abort banner).

## Additional / negative checks

- With no eligible commit selected, **Revert…** is disabled.
