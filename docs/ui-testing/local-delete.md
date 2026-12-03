# Delete…

## Metadata

- **Menu:** Local
- **Action ID:** `local.delete`
- **Scenario file:** `local-delete.md`
- **Default shortcut:** Delete (omitted from macOS AppKit menu to preserve text deletion)
- **Product status:** implemented

## When the item is enabled

All selected files in Changes are untracked or ignored and discard is allowed.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has untracked `scratch/local.txt`.

## Tester actions

1. Select `scratch/local.txt` in Changes.
2. Open **Local → Delete…**.
3. Review the confirmation dialog, tick confirmation, and confirm deletion.

## Expected result

- Selected untracked/ignored file is deleted from disk and removed from Changes.

## Additional / negative checks

- Selecting any tracked file disables **Delete…**.
