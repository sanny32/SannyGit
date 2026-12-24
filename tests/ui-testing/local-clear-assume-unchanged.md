# Clear Assume Unchanged

## Metadata

- **Menu:** Local → Assume Unchanged
- **Action ID:** `local.clear_assume_unchanged`
- **Scenario file:** `local-clear-assume-unchanged.md`
- **Product status:** implemented

## When the item is enabled

One or more tracked files are selected in the Changes list and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- A file is flagged `assume-unchanged` and visible via **View → Show 'Assume Unchanged' Files**.

## Tester actions

1. Select the `assume-unchanged` file in the Changes list.
2. Open **Local → Assume Unchanged → Clear Assume Unchanged**.

## Expected result

- Git clears the `assume-unchanged` bit (`git update-index --no-assume-unchanged`) and resumes normal change tracking for the file.
