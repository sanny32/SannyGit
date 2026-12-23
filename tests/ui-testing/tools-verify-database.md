# Verify Database

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.verify_database`
- **Scenario file:** `tools-verify-database.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected and refresh is allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Tools → Verify Database**.
2. Observe the loading spinner (optionally test **Cancel** during a large repo check), wait for completion, then test **Copy** and **OK** / **Esc**.

## Expected result

- Output dialog displays `git fsck` results (or “Database verification passed with no issues.”).
- Dialog size stays stable between loading and finished states; reopening resets scroll position to the top.
