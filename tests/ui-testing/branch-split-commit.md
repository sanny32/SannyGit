# Split…

## Metadata

- **Menu:** Branch
- **Action ID:** `branch.split_commit`
- **Scenario file:** `branch-split-commit.md`
- **Product status:** implemented

## When the item is enabled

A rewritable commit is selected in Journal/History.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a rewritable commit in Journal.
2. Open **Branch → Split…**.
3. Inspect the split workflow and confirm or cancel.

## Expected result

- Opens/starts the split-commit workflow allowing the commit's changes to be split into multiple commits.

## Additional / negative checks

- Disabled when no commit is selected or the commit is not rewritable.
