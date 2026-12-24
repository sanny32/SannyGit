# Modify…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.modify_commit`
- **Scenario file:** `branch-modify-commit.md`
- **Product status:** implemented

## When the item is enabled

A rewritable commit is selected in Journal/History.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a local unpushed commit (or enable **Allow modifying pushed commits** in Preferences) in Journal.
2. Open **Branch → Modify…**.
3. Inspect the interactive modify workflow and confirm or cancel.

## Expected result

- Starts modifying the selected commit (or opens the rewrite dialog) so changes can be amended into that commit.

## Additional / negative checks

- Disabled when no commit is selected or the commit is not rewritable.
