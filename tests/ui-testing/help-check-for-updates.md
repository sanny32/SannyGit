# Check for Updates…

## Metadata

- **Menu:** Help
- **Action ID:** `help.check_for_updates`
- **Scenario file:** `help-check-for-updates.md`
- **Product status:** implemented

## When the item is enabled

Always enabled.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Help** menu and choose **Check for Updates…**.

## Expected result

- Checks the configured update endpoint and reports whether a newer SannyGit release is available or the current build is up to date.
