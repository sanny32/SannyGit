# New Window

## Metadata

- **Menu:** Repository / Window
- **Action ID:** `repository.new_window`
- **Scenario file:** `repository-new-window.md`
- **Default shortcut:** Ctrl+Shift+N (Cmd+Shift+N on macOS)
- **Product status:** implemented

## When the item is enabled

Enabled while the app is not running a background Git operation (no busy indicator).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` and open `~/SannyGit-playground/working`.

## Tester actions

1. Open the **Repository** menu and choose **New Window**.
2. Wait for a second application window to appear.
3. In the new window, open the same or another repository via **Add or Create…**.

## Expected result

- A separate SannyGit window opens without closing the current one.
- Windows are independent: changing the repository in one does not break the other.

## Additional / negative checks

- With a modal dialog open, the item should be disabled.
