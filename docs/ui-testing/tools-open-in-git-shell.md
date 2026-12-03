# Open in Git-Shell

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.open_in_git_shell`
- **Scenario file:** `tools-open-in-git-shell.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected and refresh is allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Tools → Open in Git-Shell**.

## Expected result

- A Git-ready shell (Git Bash on Windows when available, or system shell on macOS/Linux) opens in the target directory.
