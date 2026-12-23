# Unset Executable Flag

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.unset_executable_flag`
- **Scenario file:** `tools-unset-executable-flag.md`
- **Product status:** implemented

## When the item is enabled

At least one tracked non-deleted file is selected in Changes and working-tree mutations are allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a tracked file whose executable flag is set in Changes.
2. Open **Tools → Unset Executable Flag**.

## Expected result

- Git index mode updates to non-executable (`100644`, verifiable with `git ls-files -s`) and status reports “Executable flag unset”.
