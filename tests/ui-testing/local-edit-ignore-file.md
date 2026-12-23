# Edit Ignore File…

## Metadata

- **Menu:** Local
- **Action ID:** `local.edit_ignore_file`
- **Scenario file:** `local-edit-ignore-file.md`
- **Product status:** implemented

## When the item is enabled

An open repository is selected and not busy.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **Local → Edit Ignore File…**.

## Expected result

- The repository's `.gitignore` opens in the system's default text editor (creating or targeting root `.gitignore`).
