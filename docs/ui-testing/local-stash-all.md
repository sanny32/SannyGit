# Stash All…

## Metadata

- **Menu:** Local
- **Action ID:** `local.stash_all`
- **Scenario file:** `local-stash-all.md`
- **Default shortcut:** Ctrl+S (Cmd+S on macOS)
- **Product status:** implemented

## When the item is enabled

Open repository with stash mutations allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Local → Stash All…** (or press **Ctrl+S** / **Cmd+S**).
2. Enter a stash message, optionally check **Include untracked files**, and click **Save Stash**.

## Expected result

- A new stash entry appears in the Branches panel **Stashes** section and `git stash list`; working tree clears.
