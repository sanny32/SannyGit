# Full Screen / Enter Full Screen

## Metadata

- **Menu:** View / Window
- **Action ID:** `window.full_screen / view.enter_full_screen`
- **Scenario file:** `window-full-screen.md`
- **Default shortcut:** F11 (Ctrl+Cmd+F on macOS)
- **Product status:** implemented

## When the item is enabled

Always.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **View → Enter Full Screen** or **Window → Full Screen** (or press **F11** / **Ctrl+Cmd+F**).
2. Check that the item shows a checkmark while in full screen, then trigger it again to exit.

## Expected result

- Window enters and exits full-screen mode cleanly.
