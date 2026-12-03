# Show Ignored Files

## Metadata

- **Menu:** View
- **Action ID:** `view.show_ignored`
- **Scenario file:** `view-show-ignored.md`
- **Default shortcut:** Ctrl+3 (Cmd+3 on macOS)
- **Product status:** implemented

## When the item is enabled

An open repository is selected and not busy (checkable toggle).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.
- Playground has ignored file `tmp/cache.bin`.

## Tester actions

1. Enable **View → Show Ignored Files** (or press **Ctrl+3** / **Cmd+3**).
2. Disable it again.

## Expected result

- `tmp/cache.bin` loads and appears with Ignored status when checked, and disappears when unchecked.
