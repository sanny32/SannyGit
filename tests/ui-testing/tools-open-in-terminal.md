# Open in Terminal

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.open_in_terminal`
- **Scenario file:** `tools-open-in-terminal.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected and refresh is allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Tools → Open in Terminal**.

## Expected result

- The system terminal launches with its working directory set to the selected file's folder (or repository root).
