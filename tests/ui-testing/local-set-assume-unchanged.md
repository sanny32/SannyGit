# Set Assume Unchanged

## Metadata

- **Menu:** Local → Assume Unchanged
- **Action ID:** `local.set_assume_unchanged`
- **Scenario file:** `local-set-assume-unchanged.md`
- **Product status:** implemented

## When the item is enabled

One or more tracked files are selected in the Changes list and no blocking operation is running.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Select a tracked file (such as `docs/notes.md`) in the Changes list.
2. Open **Local → Assume Unchanged → Set Assume Unchanged**.
3. Enable **View → Show 'Assume Unchanged' Files** to verify.

## Expected result

- Git sets the `assume-unchanged` index bit on the selected file (`git ls-files -v` shows lowercase prefix).
- The file disappears from normal changes until cleared or revealed via **Show 'Assume Unchanged' Files**.
