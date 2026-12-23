# Show Toolbar

## Metadata

- **Menu:** View
- **Action ID:** `view.show_toolbar`
- **Scenario file:** `view-show-toolbar.md`
- **Product status:** implemented

## When the item is enabled

Always (checkable toggle).

## Preconditions

- A SannyGit build is installed on the target OS (macOS: system menu bar; Windows/Linux: in-window menu bar).
- If needed, prepare the playground: run `./tests/manual-playground/setup.sh` (or `.\tests\manual-playground\setup.ps1` on Windows) and open `~/SannyGit-playground/working`.

## Tester actions

1. Open **View** and verify **Show Toolbar** is checked while the toolbar is visible.
2. Click **Show Toolbar** to hide the toolbar, then click it again to restore it.

## Expected result

- The main toolbar hides and reappears cleanly, and the checkmark reflects current visibility.
