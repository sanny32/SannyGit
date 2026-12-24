# Fix Case-Change…

## Metadata

- **Menu:** Local
- **Action ID:** `local.fix_case_change`
- **Scenario file:** `local-fix-case-change.md`
- **Product status:** implemented

## When the item is enabled

An eligible file is selected in the Changes list and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a tracked file in the Changes list.
2. Open the **Local** menu and choose **Fix Case-Change…**.
3. Enter a casing change or inspect the dialog and confirm/cancel.

## Expected result

- The Fix Case-Change dialog opens and performs a case-only `git mv` when confirmed on case-insensitive filesystems.
