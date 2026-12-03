# Set Executable Flag

## Metadata

- **Menu:** Tools
- **Action ID:** `tools.set_executable_flag`
- **Scenario file:** `tools-set-executable-flag.md`
- **Product status:** implemented

## When the item is enabled

At least one tracked non-deleted file is selected in Changes and working-tree mutations are allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a tracked modified/staged file (e.g. `docs/notes.md`) in Changes.
2. Open **Tools → Set Executable Flag**.

## Expected result

- Git index mode updates to executable (`100755`, verifiable with `git ls-files -s`) and status reports “Executable flag set”.

## Additional / negative checks

- Selecting only untracked or deleted files disables **Set Executable Flag**.
