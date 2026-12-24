# Rebase To HEAD…

## Metadata

- **Menu:** Branch → Rebase
- **Action ID:** `menu.rebase_to_head`
- **Scenario file:** `menu-rebase-to-head.md`
- **Product status:** implemented

## When the item is enabled

A non-current local branch can be rebased onto HEAD and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a diverged branch (such as `experiment/diverged`) in the Branches panel.
2. Open **Branch → Rebase → Rebase To HEAD…**.
3. Review the target and confirm or cancel.

## Expected result

- The Rebase To HEAD dialog opens; confirming rebases the selected branch onto current HEAD.
