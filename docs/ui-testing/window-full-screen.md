# Full Screen

## Metadata

- **Menu:** Window
- **Action ID:** `window.full_screen`
- **Scenario file:** `window-full-screen.md`
- **Default shortcut:** F11
- **Product status:** implemented

## When the item is enabled

Always.

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Window** menu and choose **Full Screen**.
2. Repeat to exit full screen.

## Expected result

- Window toggles full-screen mode.
